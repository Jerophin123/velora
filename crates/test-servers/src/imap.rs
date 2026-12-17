use base64::{Engine, engine::general_purpose::STANDARD};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};

use crate::{MONTHS, Shared, Stream, TOKEN, USER, calendar, store::Message};

type Io = std::io::Result<()>;

struct Connection {
    stream: BufReader<Box<dyn Stream>>,
    shared: Shared,
    selected: Option<String>,
    /// How many messages the client knows about in the selected mailbox.
    reported: usize,
}

pub async fn serve(stream: Box<dyn Stream>, shared: Shared, starttls: Option<()>) -> Io {
    let mut stream = BufReader::new(stream);
    if starttls.is_some() && !shared.store().plain {
        stream.write_all(b"* OK [CAPABILITY IMAP4rev1 STARTTLS LOGINDISABLED] ready\r\n").await?;
        loop {
            let mut line = String::new();
            if stream.read_line(&mut line).await? == 0 {
                return Ok(());
            }
            let (tag, command) = line.trim_end().split_once(' ').unwrap_or((&line, ""));
            if !command.eq_ignore_ascii_case("STARTTLS") {
                let reply = format!("{tag} BAD encryption required\r\n");
                stream.write_all(reply.as_bytes()).await?;
                continue;
            }
            // Text slipped in before the handshake must not be believed by the client.
            stream
                .write_all(
                    format!("{tag} OK begin\r\n* OK [CAPABILITY EVIL] injected\r\n").as_bytes(),
                )
                .await?;
            stream.flush().await?;
            let encrypted = shared.tls.clone().accept(stream.into_inner()).await?;
            stream = BufReader::new(Box::new(encrypted));
            break;
        }
    } else {
        stream.write_all(b"* OK ready\r\n").await?;
    }
    stream.flush().await?;
    Connection { stream, shared, selected: None, reported: 0 }.run().await
}

/// Parses `1:4,9` or `5:*`.
fn in_set(set: &str, uid: u32, last: u32) -> bool {
    let number = |text: &str| if text == "*" { last } else { text.parse().unwrap_or(0) };
    set.split(',').any(|part| match part.split_once(':') {
        Some((a, b)) => {
            let (a, b) = (number(a), number(b));
            (a.min(b)..=a.max(b)).contains(&uid)
        }
        None => number(part) == uid,
    })
}

/// Splits a command into words, quoted strings and parenthesised groups.
fn words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let (mut quoted, mut escaped, mut depth, mut any) = (false, false, 0, false);
    for c in text.chars() {
        match c {
            _ if escaped => {
                word.push(c);
                escaped = false;
            }
            '\\' if quoted => escaped = true,
            '"' => {
                quoted = !quoted;
                any = true;
            }
            '(' | '[' if !quoted => {
                depth += 1;
                word.push(c);
            }
            ')' | ']' if !quoted => {
                depth -= 1;
                word.push(c);
            }
            ' ' if !quoted && depth == 0 => {
                if any || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                any = false;
            }
            c => word.push(c),
        }
    }
    if any || !word.is_empty() {
        words.push(word);
    }
    words
}

fn header_fields(raw: &[u8], wanted: &str) -> Vec<u8> {
    let end = raw.windows(4).position(|w| w == b"\r\n\r\n").map_or(raw.len(), |i| i + 2);
    let wanted: Vec<String> =
        wanted.trim_matches(['(', ')']).split(' ').map(str::to_ascii_uppercase).collect();
    let mut out = Vec::new();
    let mut keep = false;
    for line in raw[..end].split_inclusive(|byte| *byte == b'\n') {
        if !line.starts_with(b" ") && !line.starts_with(b"\t") {
            let name = line.split(|byte| *byte == b':').next().unwrap_or_default();
            let name = String::from_utf8_lossy(name).to_ascii_uppercase();
            keep = wanted.contains(&name);
        }
        if keep {
            out.extend_from_slice(line);
        }
    }
    out.extend_from_slice(b"\r\n");
    out
}

impl Connection {
    async fn send(&mut self, text: &str) -> Io {
        self.stream.write_all(text.as_bytes()).await?;
        self.stream.write_all(b"\r\n").await?;
        self.stream.flush().await
    }

    async fn line(&mut self) -> std::io::Result<Option<String>> {
        let mut line = String::new();
        let read = self.stream.read_line(&mut line).await?;
        Ok((read > 0).then(|| line.trim_end_matches(['\r', '\n']).to_owned()))
    }

    fn capabilities(&self) -> String {
        self.shared.store().capabilities.join(" ")
    }

    fn has(&self, capability: &str) -> bool {
        self.shared.store().capabilities.contains(&capability)
    }

    async fn sign_in(&mut self) -> std::io::Result<bool> {
        loop {
            let Some(line) = self.line().await? else { return Ok(false) };
            let Some((tag, command)) = line.split_once(' ') else { return Ok(false) };
            let parts = words(command);
            let password = self.shared.store().password.clone();
            let ok = match parts[0].to_ascii_uppercase().as_str() {
                "CAPABILITY" => {
                    let capabilities = self.capabilities();
                    self.send(&format!("* CAPABILITY {capabilities}")).await?;
                    self.send(&format!("{tag} OK done")).await?;
                    continue;
                }
                "LOGIN" => parts[1] == USER && parts[2] == password,
                "AUTHENTICATE" => {
                    self.send("+ ").await?;
                    let Some(answer) = self.line().await? else { return Ok(false) };
                    let answer = STANDARD.decode(answer).unwrap_or_default();
                    if parts[1].eq_ignore_ascii_case("PLAIN") {
                        answer == format!("\0{USER}\0{password}").into_bytes()
                    } else {
                        let good = answer
                            == format!("user={USER}\x01auth=Bearer {TOKEN}\x01\x01").into_bytes();
                        if !good {
                            self.send(&format!("+ {}", STANDARD.encode(r#"{"status":"401"}"#)))
                                .await?;
                            self.line().await?;
                        }
                        good
                    }
                }
                _ => false,
            };
            if ok {
                self.send(&format!("{tag} OK welcome")).await?;
                return Ok(true);
            }
            self.send(&format!("{tag} NO [AUTHENTICATIONFAILED] wrong user name or password"))
                .await?;
        }
    }

    async fn run(mut self) -> Io {
        if !self.sign_in().await? {
            return Ok(());
        }
        while let Some(line) = self.line().await? {
            let Some((tag, command)) = line.split_once(' ') else { return Ok(()) };
            self.shared.store().log.push(command.to_owned());
            if self.shared.fault(&format!("before {command}")) {
                return Ok(());
            }
            let parts = words(command);
            let mut name = parts[0].to_ascii_uppercase();
            let mut arguments = &parts[1..];
            if name == "UID" {
                name = format!("UID {}", parts[1].to_ascii_uppercase());
                arguments = &parts[2..];
            }
            let arguments: Vec<String> = arguments.to_vec();
            let result = self.execute(&name, &arguments).await?;
            if self.shared.fault(&format!("after {command}")) {
                return Ok(());
            }
            self.send(&format!("{tag} {result}")).await?;
            if name == "LOGOUT" {
                return Ok(());
            }
        }
        Ok(())
    }

    /// Returns the final status line without its tag.
    async fn execute(&mut self, name: &str, arguments: &[String]) -> std::io::Result<String> {
        let first = arguments.first().cloned().unwrap_or_default();
        Ok(match name {
            "CAPABILITY" => {
                let capabilities = self.capabilities();
                self.send(&format!("* CAPABILITY {capabilities}")).await?;
                "OK done".into()
            }
            "NOOP" | "SUBSCRIBE" => "OK done".into(),
            "LOGOUT" => {
                self.send("* BYE see you").await?;
                "OK done".into()
            }
            "LIST" => {
                let folders = self.shared.store().folders.clone();
                for folder in folders {
                    self.send(&format!("* LIST ({}) \"/\" \"{}\"", folder.attributes, folder.name))
                        .await?;
                }
                "OK done".into()
            }
            "SELECT" => {
                let (folder, modseq) = {
                    let mut store = self.shared.store();
                    let modseq = store.modseq;
                    (store.folder(&first).cloned(), modseq)
                };
                let Some(folder) = folder else {
                    return Ok("NO [NONEXISTENT] no such mailbox".into());
                };
                self.send("* FLAGS (\\Answered \\Flagged \\Deleted \\Seen \\Draft)").await?;
                self.send(
                    "* OK [PERMANENTFLAGS (\\Answered \\Flagged \\Deleted \\Seen \\Draft \\*)] ok",
                )
                .await?;
                self.send(&format!("* {} EXISTS", folder.messages.len())).await?;
                self.send(&format!("* OK [UIDVALIDITY {}] ok", folder.validity)).await?;
                self.send(&format!("* OK [UIDNEXT {}] ok", folder.next)).await?;
                if self.has("CONDSTORE") {
                    let highest =
                        folder.messages.iter().map(|m| m.modseq).max().unwrap_or(1).max(1);
                    let _ = modseq;
                    self.send(&format!("* OK [HIGHESTMODSEQ {highest}] ok")).await?;
                }
                self.reported = folder.messages.len();
                self.selected = Some(first);
                "OK [READ-WRITE] done".into()
            }
            "CREATE" => {
                let mut store = self.shared.store();
                if store.folder(&first).is_some() {
                    return Ok("NO [ALREADYEXISTS] it exists".into());
                }
                let validity = u32::try_from(store.tick()).unwrap_or(1) + 100;
                store.folders.push(crate::Folder {
                    name: first,
                    attributes: "",
                    validity,
                    next: 1,
                    messages: Vec::new(),
                });
                "OK done".into()
            }
            "RENAME" => match self.shared.store().folder(&first) {
                Some(folder) => {
                    folder.name = arguments[1].clone();
                    "OK done".into()
                }
                None => "NO no such mailbox".into(),
            },
            "DELETE" => {
                self.shared.store().folders.retain(|folder| folder.name != first);
                "OK done".into()
            }
            "APPEND" => self.append(&first, arguments).await?,
            "IDLE" => {
                // Registered before the client may assume that news is reported.
                let changed = self.shared.changed.clone();
                let notified = changed.notified();
                tokio::pin!(notified);
                notified.as_mut().enable();
                self.send("+ idling").await?;
                let mut line = String::new();
                let name = self.selected.clone().unwrap_or_default();
                let late = self.shared.store().messages(&name).len() != self.reported;
                tokio::select! {
                    () = async { if !late { notified.await } } => {
                        let count = self.shared.store().messages(&name).len();
                        self.reported = count;
                        self.send(&format!("* {count} EXISTS")).await?;
                        self.stream.read_line(&mut line).await?;
                    }
                    read = self.stream.read_line(&mut line) => { read?; }
                }
                "OK done".into()
            }
            _ if name.starts_with("UID ") => self.uid(name, arguments).await?,
            _ => "BAD unknown command".into(),
        })
    }

    async fn append(&mut self, mailbox: &str, arguments: &[String]) -> std::io::Result<String> {
        let size = arguments.last().map(|text| text.trim_matches(['{', '}'])).unwrap_or_default();
        let size: usize = size.parse().unwrap_or(0);
        if self.shared.store().folder(mailbox).is_none() {
            return Ok("NO [TRYCREATE] no such mailbox".into());
        }
        self.send("+ ready").await?;
        let mut raw = vec![0; size + 2];
        self.stream.read_exact(&mut raw).await?;
        raw.truncate(size);
        let flags =
            arguments.iter().find(|text| text.starts_with('(')).cloned().unwrap_or_default();
        let flags: Vec<&str> =
            flags.trim_matches(['(', ')']).split(' ').filter(|f| !f.is_empty()).collect();
        let mut store = self.shared.store();
        let uid = store.add(mailbox, raw, &flags);
        let validity = store.folder(mailbox).map_or(0, |folder| folder.validity);
        Ok(if store.capabilities.contains(&"UIDPLUS") {
            format!("OK [APPENDUID {validity} {uid}] done")
        } else {
            "OK done".into()
        })
    }

    async fn uid(&mut self, name: &str, arguments: &[String]) -> std::io::Result<String> {
        let Some(mailbox) = self.selected.clone() else { return Ok("BAD nothing selected".into()) };
        let messages: Vec<Message> = self.shared.store().messages(&mailbox).to_vec();
        let last = messages.last().map_or(0, |message| message.uid);
        let first = arguments.first().cloned().unwrap_or_default();
        let chosen = || messages.iter().filter(|message| in_set(&first, message.uid, last));
        let deleted = |message: &Message| message.flags.iter().any(|flag| flag == "\\Deleted");
        Ok(match name {
            "UID SEARCH" => {
                let found: Vec<String> =
                    messages.iter().filter(|m| !deleted(m)).map(|m| m.uid.to_string()).collect();
                self.send(&format!("* SEARCH {}", found.join(" "))).await?;
                "OK done".into()
            }
            "UID FETCH" => {
                let since = arguments
                    .get(2)
                    .and_then(|text| text.trim_matches(['(', ')']).strip_prefix("CHANGEDSINCE "))
                    .and_then(|text| text.parse::<u64>().ok());
                let items = &arguments[1];
                let all = words(items.trim_start_matches('(').strip_suffix(')').unwrap_or(items));
                for message in chosen().filter(|m| since.is_none_or(|since| m.modseq > since)) {
                    let number =
                        messages.iter().position(|m| m.uid == message.uid).unwrap_or(0) + 1;
                    let mut out = format!("* {number} FETCH (UID {}", message.uid).into_bytes();
                    for item in &all {
                        match item.to_ascii_uppercase().as_str() {
                            "FLAGS" => {
                                out.extend(format!(" FLAGS ({})", message.flags.join(" ")).bytes())
                            }
                            "INTERNALDATE" => {
                                let (year, month, day, h, m, s) = calendar(message.received);
                                let month = MONTHS[month - 1];
                                out.extend(
                                    format!(" INTERNALDATE \"{day:02}-{month}-{year} {h:02}:{m:02}:{s:02} +0000\"")
                                        .bytes(),
                                );
                            }
                            "RFC822.SIZE" => {
                                out.extend(format!(" RFC822.SIZE {}", message.raw.len()).bytes())
                            }
                            "BODY.PEEK[]" => {
                                out.extend(
                                    format!(" BODY[] {{{}}}\r\n", message.raw.len()).bytes(),
                                );
                                out.extend_from_slice(&message.raw);
                            }
                            item if item.starts_with("BODY.PEEK[HEADER.FIELDS") => {
                                let fields = item
                                    .trim_start_matches("BODY.PEEK[HEADER.FIELDS ")
                                    .trim_end_matches(']');
                                let header = header_fields(&message.raw, fields);
                                out.extend(
                                    format!(
                                        " BODY[HEADER.FIELDS {fields}] {{{}}}\r\n",
                                        header.len()
                                    )
                                    .bytes(),
                                );
                                out.extend_from_slice(&header);
                            }
                            _ => {}
                        }
                    }
                    if since.is_some() {
                        out.extend(format!(" MODSEQ ({})", message.modseq).bytes());
                    }
                    out.extend_from_slice(b")\r\n");
                    self.stream.write_all(&out).await?;
                }
                "OK done".into()
            }
            "UID STORE" => {
                let mut store = self.shared.store();
                let on = arguments[1].starts_with('+');
                for message in chosen() {
                    for flag in arguments[2].trim_matches(['(', ')']).split(' ') {
                        store.set_flag(&mailbox, message.uid, flag, on);
                    }
                }
                "OK done".into()
            }
            "UID EXPUNGE" => {
                let mut store = self.shared.store();
                for message in chosen().filter(|m| deleted(m)) {
                    store.remove(&mailbox, message.uid);
                }
                "OK done".into()
            }
            "UID COPY" | "UID MOVE" => {
                let moving = name == "UID MOVE";
                let mut pairs = Vec::new();
                let validity = {
                    let mut store = self.shared.store();
                    let Some(validity) = store.folder(&arguments[1]).map(|folder| folder.validity)
                    else {
                        return Ok("NO [TRYCREATE] no such mailbox".into());
                    };
                    for message in chosen() {
                        if let Some(uid) =
                            store.transfer(&mailbox, message.uid, &arguments[1], !moving)
                        {
                            pairs.push((message.uid.to_string(), uid.to_string()));
                        }
                    }
                    validity
                };
                let (from, to): (Vec<_>, Vec<_>) = pairs.into_iter().unzip();
                let code = if self.has("UIDPLUS") && !from.is_empty() {
                    format!("[COPYUID {validity} {} {}] ", from.join(","), to.join(","))
                } else {
                    String::new()
                };
                if moving {
                    // RFC 6851 sends it in an untagged response.
                    if !code.is_empty() {
                        self.send(&format!("* OK {code}moved")).await?;
                    }
                    for _ in &from {
                        self.send("* 1 EXPUNGE").await?;
                    }
                    "OK done".into()
                } else {
                    format!("OK {code}done")
                }
            }
            _ => "BAD unknown command".into(),
        })
    }
}
