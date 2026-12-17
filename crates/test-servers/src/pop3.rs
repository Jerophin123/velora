use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::{Shared, Stream, USER};

type Io = std::io::Result<()>;

async fn send(stream: &mut BufReader<Box<dyn Stream>>, text: &str) -> Io {
    stream.write_all(text.as_bytes()).await?;
    stream.write_all(b"\r\n").await?;
    stream.flush().await
}

pub async fn serve(stream: Box<dyn Stream>, shared: Shared, starttls: Option<()>) -> Io {
    let mut stream = BufReader::new(stream);
    send(&mut stream, "+OK POP3 ready").await?;
    let mut encrypted = starttls.is_none() || shared.store().plain;
    let mut user = String::new();
    let mut signed_in = false;
    let messages = shared.store().messages("INBOX").to_vec();
    let mut deleted: Vec<usize> = Vec::new();
    loop {
        let mut line = String::new();
        if stream.read_line(&mut line).await? == 0 {
            return Ok(());
        }
        let line = line.trim_end().to_owned();
        let (command, argument) = line.split_once(' ').unwrap_or((&line, ""));
        let command = command.to_ascii_uppercase();
        if command != "PASS" {
            shared.store().log.push(line.clone());
        }
        if shared.fault(&format!("pop3 {line}")) {
            return Ok(());
        }
        let message = argument
            .parse::<usize>()
            .ok()
            .and_then(|number| Some((number - 1, messages.get(number - 1)?)));
        match command.as_str() {
            "STLS" if !encrypted => {
                send(&mut stream, "+OK begin").await?;
                let tls = shared.tls.clone().accept(stream.into_inner()).await?;
                stream = BufReader::new(Box::new(tls));
                encrypted = true;
            }
            "QUIT" => {
                for index in &deleted {
                    let uid = messages[*index].uid;
                    shared.store().remove("INBOX", uid);
                }
                return send(&mut stream, "+OK bye").await;
            }
            _ if !encrypted => send(&mut stream, "-ERR encryption required").await?,
            "USER" => {
                user = argument.to_owned();
                send(&mut stream, "+OK").await?;
            }
            "PASS" => {
                signed_in = user == USER && argument == shared.store().password;
                send(
                    &mut stream,
                    if signed_in { "+OK" } else { "-ERR [AUTH] wrong user name or password" },
                )
                .await?;
            }
            _ if !signed_in => send(&mut stream, "-ERR sign in first").await?,
            "UIDL" => {
                send(&mut stream, "+OK").await?;
                for (index, message) in messages.iter().enumerate() {
                    send(&mut stream, &format!("{} {}", index + 1, message.id)).await?;
                }
                send(&mut stream, ".").await?;
            }
            "RETR" => match message {
                Some((_, message)) => {
                    send(&mut stream, "+OK").await?;
                    for line in message.raw.split_inclusive(|byte| *byte == b'\n') {
                        if line.starts_with(b".") {
                            stream.write_all(b".").await?;
                        }
                        stream.write_all(line).await?;
                    }
                    send(&mut stream, ".").await?;
                }
                None => send(&mut stream, "-ERR no such message").await?,
            },
            "DELE" => match message {
                Some((index, _)) => {
                    deleted.push(index);
                    send(&mut stream, "+OK").await?;
                }
                None => send(&mut stream, "-ERR no such message").await?,
            },
            _ => send(&mut stream, "-ERR unknown command").await?,
        }
    }
}
