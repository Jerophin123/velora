use base64::{Engine, engine::general_purpose::STANDARD};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::{Sent, Shared, Stream, TOKEN, USER};

type Io = std::io::Result<()>;

async fn send(stream: &mut BufReader<Box<dyn Stream>>, text: &str) -> Io {
    stream.write_all(text.as_bytes()).await?;
    stream.write_all(b"\r\n").await?;
    stream.flush().await
}

pub async fn serve(stream: Box<dyn Stream>, shared: Shared, starttls: Option<()>) -> Io {
    let mut stream = BufReader::new(stream);
    send(&mut stream, "220 localhost ESMTP").await?;
    let mut encrypted = starttls.is_none() || shared.store().plain;
    let mut signed_in = shared.store().relay;
    let (mut from, mut to) = (String::new(), Vec::new());
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let line = line.trim_end().to_owned();
        let upper = line.to_ascii_uppercase();
        if !upper.starts_with("AUTH") {
            shared.store().log.push(line.clone());
        }
        if shared.fault(&format!("smtp {upper}")) {
            return Ok(());
        }
        if upper.starts_with("EHLO") {
            let offer = if encrypted {
                "250-AUTH PLAIN LOGIN XOAUTH2\r\n250-SMTPUTF8"
            } else {
                "250-STARTTLS"
            };
            send(&mut stream, &format!("250-localhost\r\n{offer}\r\n250 8BITMIME")).await?;
        } else if upper == "STARTTLS" && !encrypted {
            send(&mut stream, "220 go ahead").await?;
            let tls = shared.tls.clone().accept(stream.into_inner()).await?;
            stream = BufReader::new(Box::new(tls));
            encrypted = true;
        } else if !encrypted {
            send(&mut stream, "530 encryption required").await?;
        } else if let Some(answer) = line.strip_prefix("AUTH PLAIN ") {
            let (user, password) = {
                let store = shared.store();
                let usual = || (USER.to_owned(), store.password.clone());
                store.smtp_sign_in.clone().unwrap_or_else(usual)
            };
            signed_in = STANDARD.decode(answer).unwrap_or_default()
                == format!("\0{user}\0{password}").into_bytes();
            send(
                &mut stream,
                if signed_in { "235 welcome" } else { "535 5.7.8 wrong user name or password" },
            )
            .await?;
        } else if let Some(answer) = line.strip_prefix("AUTH XOAUTH2 ") {
            let expected = format!("user={USER}\x01auth=Bearer {TOKEN}\x01\x01");
            signed_in = STANDARD.decode(answer).unwrap_or_default() == expected.into_bytes();
            send(&mut stream, if signed_in { "235 welcome" } else { "535 5.7.8 token rejected" })
                .await?;
        } else if !signed_in {
            send(&mut stream, "530 sign in first").await?;
        } else if upper.starts_with("MAIL FROM:") {
            from = address(&line);
            to.clear();
            send(&mut stream, "250 ok").await?;
        } else if upper.starts_with("RCPT TO:") {
            let recipient = address(&line);
            if shared.store().rejected.contains(&recipient) {
                send(&mut stream, "550 5.1.1 no such user").await?;
            } else {
                to.push(recipient);
                send(&mut stream, "250 ok").await?;
            }
        } else if upper == "DATA" {
            send(&mut stream, "354 go ahead").await?;
            let mut raw = String::new();
            loop {
                let mut line = String::new();
                if stream.read_line(&mut line).await? == 0 {
                    return Ok(());
                }
                if line == ".\r\n" {
                    break;
                }
                raw.push_str(line.strip_prefix('.').unwrap_or(&line));
            }
            shared.store().sent.push(Sent { from: from.clone(), to: to.clone(), raw });
            // Accepted, but the client never hears about it.
            if shared.fault("smtp after content") {
                return Ok(());
            }
            send(&mut stream, "250 2.0.0 accepted").await?;
        } else if upper == "QUIT" {
            return send(&mut stream, "221 bye").await;
        } else {
            send(&mut stream, "500 unknown command").await?;
        }
    }
}

fn address(line: &str) -> String {
    let start = line.find('<').map_or(0, |index| index + 1);
    let end = line.find('>').unwrap_or(line.len());
    line[start..end].to_owned()
}
