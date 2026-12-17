use std::collections::HashMap;

/// Everything the servers know. Tests change it directly.
pub struct Store {
    pub folders: Vec<Folder>,
    pub modseq: u64,
    /// Messages arrive this long after 1970, plus one second for every change so far.
    pub epoch: u64,
    /// Accepted by the SMTP server or submitted over JMAP.
    pub sent: Vec<Sent>,
    /// IMAP capabilities. Remove some to behave like a simpler server.
    pub capabilities: Vec<&'static str>,
    /// See [`crate::TestServer::break_at`].
    pub faults: Vec<String>,
    /// Closes every new connection.
    pub offline: bool,
    pub password: String,
    /// The ports without implicit TLS accept passwords unencrypted, like very old servers.
    pub plain: bool,
    /// SMTP accepts messages without a sign-in.
    pub relay: bool,
    /// SMTP wants this user name and password instead of the usual ones.
    pub smtp_sign_in: Option<(String, String)>,
    /// SMTP refuses these recipients.
    pub rejected: Vec<String>,
    /// Commands received, without secrets.
    pub log: Vec<String>,
    /// Destroyed JMAP messages, with the state at that time.
    pub destroyed: Vec<(u64, String)>,
    /// JMAP cannot calculate changes before this state.
    pub oldest_state: u64,
    /// The PKCE challenge that the next token request has to match.
    pub challenge: String,
    /// Refresh tokens no longer work.
    pub withdrawn: bool,
    uploads: HashMap<String, Vec<u8>>,
}

#[derive(Debug, Clone)]
pub struct Folder {
    pub name: String,
    pub attributes: &'static str,
    pub validity: u32,
    pub next: u32,
    pub messages: Vec<Message>,
}

#[derive(Debug, Clone)]
pub struct Message {
    pub uid: u32,
    /// Stable across folders, for POP3 and JMAP.
    pub id: String,
    pub flags: Vec<String>,
    pub raw: Vec<u8>,
    pub modseq: u64,
    pub created: u64,
    /// When it arrived, in seconds since 1970.
    pub received: u64,
}

#[derive(Debug, Clone)]
pub struct Sent {
    pub from: String,
    pub to: Vec<String>,
    pub raw: String,
}

impl Default for Store {
    fn default() -> Self {
        let folder = |name: &str, attributes| Folder {
            name: name.into(),
            attributes,
            validity: 100,
            next: 1,
            messages: Vec::new(),
        };
        Self {
            folders: vec![
                folder("INBOX", ""),
                folder("Sent", "\\Sent"),
                folder("Drafts", "\\Drafts"),
                folder("Archive", "\\Archive"),
                folder("Junk", "\\Junk"),
                folder("Trash", "\\Trash"),
                folder("Projects/Caf&AOk-", ""),
            ],
            modseq: 1,
            // 1 March 2026, 09:00 UTC.
            epoch: 1_772_355_600,
            sent: Vec::new(),
            capabilities: vec![
                "IMAP4rev1",
                "IDLE",
                "MOVE",
                "UIDPLUS",
                "CONDSTORE",
                "SPECIAL-USE",
                "AUTH=PLAIN",
                "AUTH=XOAUTH2",
            ],
            faults: Vec::new(),
            offline: false,
            password: crate::PASSWORD.into(),
            plain: false,
            relay: false,
            smtp_sign_in: None,
            rejected: Vec::new(),
            log: Vec::new(),
            destroyed: Vec::new(),
            oldest_state: 0,
            challenge: String::new(),
            withdrawn: false,
            uploads: HashMap::new(),
        }
    }
}

impl Store {
    pub(crate) fn uploads(&mut self) -> &mut HashMap<String, Vec<u8>> {
        &mut self.uploads
    }

    pub fn folder(&mut self, name: &str) -> Option<&mut Folder> {
        self.folders.iter_mut().find(|folder| folder.name == name)
    }

    pub fn tick(&mut self) -> u64 {
        self.modseq += 1;
        self.modseq
    }

    pub fn add(&mut self, mailbox: &str, raw: Vec<u8>, flags: &[&str]) -> u32 {
        let modseq = self.tick();
        let received = self.epoch + modseq;
        let folder = self.folder(mailbox).expect("mailbox");
        let uid = folder.next;
        folder.next += 1;
        folder.messages.push(Message {
            uid,
            id: format!("M{modseq}"),
            flags: flags.iter().map(|&flag| flag.to_owned()).collect(),
            raw,
            modseq,
            created: modseq,
            received,
        });
        uid
    }

    pub fn messages(&self, mailbox: &str) -> &[Message] {
        &self.folders.iter().find(|folder| folder.name == mailbox).expect("mailbox").messages
    }

    pub fn set_flag(&mut self, mailbox: &str, uid: u32, flag: &str, on: bool) {
        let modseq = self.tick();
        let folder = self.folder(mailbox).expect("mailbox");
        if let Some(message) = folder.messages.iter_mut().find(|message| message.uid == uid) {
            message.flags.retain(|existing| !existing.eq_ignore_ascii_case(flag));
            if on {
                message.flags.push(flag.to_owned());
            }
            message.modseq = modseq;
        }
    }

    pub fn remove(&mut self, mailbox: &str, uid: u32) {
        let modseq = self.tick();
        let folder = self.folder(mailbox).expect("mailbox");
        if let Some(index) = folder.messages.iter().position(|message| message.uid == uid) {
            let message = folder.messages.remove(index);
            self.destroyed.push((modseq, message.id));
        }
    }

    /// Copies or moves a message. Returns its new identifier.
    pub fn transfer(&mut self, from: &str, uid: u32, to: &str, keep: bool) -> Option<u32> {
        let modseq = self.tick();
        self.folder(to)?;
        let source = self.folder(from)?;
        let index = source.messages.iter().position(|message| message.uid == uid)?;
        let mut message =
            if keep { source.messages[index].clone() } else { source.messages.remove(index) };
        if keep {
            message.id = format!("M{modseq}");
            message.created = modseq;
        }
        let target = self.folder(to)?;
        message.uid = target.next;
        message.modseq = modseq;
        target.next += 1;
        let uid = message.uid;
        target.messages.push(message);
        Some(uid)
    }
}
