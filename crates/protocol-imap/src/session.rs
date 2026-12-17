use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use async_imap::{
    Authenticator, Client, Session,
    error::Error,
    extensions::idle::IdleResponse,
    imap_proto::{NameAttribute, Response, ResponseCode, Status, rfc4315::UidSetMember},
    types::{Capability, Fetch, Flag, Mailbox},
};
use async_trait::async_trait;
use futures::TryStreamExt;
use serde::{Deserialize, Serialize};
use tokio::{sync::Notify, time::timeout};
use velora_domain::{
    Endpoint, Envelope, Flags, MailboxRole, RemoteMailbox, Security, role_from_name,
};
use velora_protocol_core::{
    CONNECT_TIMEOUT, Changes, Credentials, MailError, MailSession, MailStream, Result, ServerFlag,
    Tls,
};

use crate::{names, uids};

type Stream = MailStream;

/// Flags are read in blocks this large.
const FLAG_BLOCK: usize = 5_000;
const HEADER_FIELDS: &str =
    "FROM SENDER TO CC BCC REPLY-TO SUBJECT DATE MESSAGE-ID IN-REPLY-TO REFERENCES CONTENT-TYPE";

/// What has to be equal for a mailbox to be unchanged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct State {
    validity: u32,
    next: u32,
    exists: u32,
    modseq: Option<u64>,
}

struct Selected {
    name: String,
    /// New keywords can be stored.
    keywords: bool,
}

pub struct ImapSession {
    /// Absent only while waiting, or after waiting failed.
    session: Option<Session<Stream>>,
    capabilities: HashSet<String>,
    selected: Option<Selected>,
    /// What each mailbox looked like when it was last read.
    read: HashMap<String, State>,
    delimiter: String,
}

impl State {
    fn of(info: &Mailbox) -> Self {
        Self {
            validity: info.uid_validity.unwrap_or(0),
            next: info.uid_next.unwrap_or(0),
            exists: info.exists,
            modseq: info.highest_modseq.filter(|modseq| *modseq > 0),
        }
    }
}

struct XOAuth2 {
    message: Option<String>,
}

impl Authenticator for XOAuth2 {
    type Response = String;

    // After a rejection the server sends a second challenge, which needs an empty answer.
    fn process(&mut self, _challenge: &[u8]) -> String {
        self.message.take().unwrap_or_default()
    }
}

struct Plain(String);

impl Authenticator for Plain {
    type Response = String;

    fn process(&mut self, _challenge: &[u8]) -> String {
        self.0.clone()
    }
}

fn mail_error(error: Error) -> MailError {
    match error {
        Error::Io(error) => error.into(),
        Error::ConnectionLost => MailError::Network("the connection was lost".into()),
        Error::No(text) => refusal(&text),
        Error::Bad(text) => MailError::Protocol(information(&text)),
        Error::Validate(_) => {
            MailError::Refused("the name contains a character that is not allowed".into())
        }
        Error::Append => MailError::Refused("the message was not accepted".into()),
        // Parse errors can quote message content, so they are not passed on.
        _ => MailError::Protocol("the answer could not be read".into()),
    }
}

/// The library reports `code: …, info: Some("text")`. Only the text means something to people.
fn information(text: &str) -> String {
    let info = text.split_once("info: Some(\"").and_then(|(_, rest)| rest.strip_suffix("\")"));
    let info = info.unwrap_or("no reason given").replace("\\\"", "\"");
    // A code the library does not know stays in the text.
    match info.strip_prefix('[').and_then(|rest| rest.split_once("] ")) {
        Some((_, text)) => text.to_owned(),
        None => info,
    }
}

fn refusal(text: &str) -> MailError {
    let upper = text.to_uppercase();
    let info = information(text);
    let busy = ["UNAVAILABLE", "INUSE", "LIMIT", "TOO MANY", "TRY AGAIN", "THROTTL"];
    if busy.iter().any(|word| upper.contains(word)) {
        MailError::Busy(info)
    } else {
        MailError::Refused(info)
    }
}

fn auth_error(error: Error) -> MailError {
    match mail_error(error) {
        MailError::Refused(text) | MailError::Protocol(text) => MailError::Auth(text),
        other => other,
    }
}

async fn greeting<T>(client: &mut Client<T>) -> Result<()>
where
    T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + std::fmt::Debug + Send,
{
    let response = timeout(CONNECT_TIMEOUT, client.read_response())
        .await
        .map_err(|_| MailError::Network("the server did not answer".into()))??
        .ok_or_else(|| MailError::Network("the server closed the connection".into()))?;
    match response.parsed() {
        Response::Data { status: Status::Ok, .. } => Ok(()),
        Response::Data { status: Status::Bye, outcome } => Err(MailError::Busy(
            outcome.information.as_deref().unwrap_or("no reason given").to_owned(),
        )),
        _ => Err(MailError::Protocol("this does not look like an IMAP server".into())),
    }
}

impl ImapSession {
    pub async fn connect(
        tls: &Tls,
        endpoint: &Endpoint,
        credentials: &Credentials,
    ) -> Result<Self> {
        let stream = match endpoint.security {
            Security::Tls => tls.connect(endpoint).await?,
            Security::None => MailStream::Plain(tls.tcp(endpoint).await?),
            Security::StartTls => {
                let mut client = Client::new(tls.tcp(endpoint).await?);
                greeting(&mut client).await?;
                client.run_command_and_check_ok("STARTTLS", None).await.map_err(|error| {
                    match mail_error(error) {
                        MailError::Refused(_) | MailError::Protocol(_) => {
                            MailError::Unsupported("encrypted connections on this port".into())
                        }
                        other => other,
                    }
                })?;
                // Anything the server sent before encryption started is thrown away here, so it
                // cannot be mistaken for a protected answer.
                tls.upgrade(&endpoint.host, client.into_inner()).await?
            }
        };
        let mut client = Client::new(stream);
        if endpoint.security != Security::StartTls {
            greeting(&mut client).await?;
        }
        let sign_in = Self::authenticate(client, credentials);
        let mut session = timeout(CONNECT_TIMEOUT * 2, sign_in)
            .await
            .map_err(|_| MailError::Network("signing in timed out".into()))??;

        let capabilities = session.capabilities().await.map_err(mail_error)?;
        let capabilities: HashSet<String> = capabilities
            .iter()
            .map(|capability| match capability {
                Capability::Imap4rev1 => "IMAP4REV1".to_owned(),
                Capability::Auth(name) => format!("AUTH={name}").to_uppercase(),
                Capability::Atom(name) => name.to_uppercase(),
            })
            .collect();
        Ok(Self {
            session: Some(session),
            capabilities,
            selected: None,
            read: HashMap::new(),
            delimiter: "/".into(),
        })
    }

    async fn authenticate(
        client: Client<Stream>,
        credentials: &Credentials,
    ) -> Result<Session<Stream>> {
        match credentials {
            Credentials::OAuth { username, access_token } => {
                let message = Credentials::xoauth2(username, access_token).to_string();
                client
                    .authenticate("XOAUTH2", XOAuth2 { message: Some(message) })
                    .await
                    .map_err(|(error, _)| auth_error(error))
            }
            Credentials::Password { username, password } => {
                let plain = || Plain(format!("\0{username}\0{}", password.expose()));
                // LOGIN is the most widely supported, but only carries ASCII reliably.
                if !username.is_ascii() || !password.expose().is_ascii() {
                    let result = client.authenticate("PLAIN", plain()).await;
                    return result.map_err(|(error, _)| auth_error(error));
                }
                match client.login(username, password.expose()).await {
                    Ok(session) => Ok(session),
                    Err((Error::Bad(_), client)) => client
                        .authenticate("PLAIN", plain())
                        .await
                        .map_err(|(error, _)| auth_error(error)),
                    Err((error, _)) => Err(auth_error(error)),
                }
            }
        }
    }

    fn has(&self, capability: &str) -> bool {
        self.capabilities.contains(capability)
    }

    fn session(&mut self) -> Result<&mut Session<Stream>> {
        self.session.as_mut().ok_or_else(|| MailError::Network("the connection was lost".into()))
    }

    /// A rev2-only server sends names as they are; everyone else encodes them.
    fn encode(&self, name: &str) -> String {
        if self.has("IMAP4REV1") { names::encode(name) } else { name.to_owned() }
    }

    fn remote_path(&self, path: &str) -> Result<String> {
        if path.contains(char::is_control) {
            return Err(MailError::Refused(
                "the name contains a character that is not allowed".into(),
            ));
        }
        Ok(self.encode(&path.replace('/', &self.delimiter)))
    }

    async fn select(&mut self, mailbox: &str) -> Result<Mailbox> {
        self.selected = None;
        let condstore = self.has("CONDSTORE") || self.has("QRESYNC");
        let session = self.session()?;
        let info = if condstore {
            session.select_condstore(mailbox).await
        } else {
            session.select(mailbox).await
        }
        .map_err(mail_error)?;
        self.selected = Some(Selected {
            name: mailbox.to_owned(),
            keywords: info.permanent_flags.contains(&Flag::MayCreate),
        });
        Ok(info)
    }

    async fn ensure_selected(&mut self, mailbox: &str) -> Result<()> {
        if self.selected.as_ref().is_none_or(|selected| selected.name != mailbox) {
            self.select(mailbox).await?;
        }
        Ok(())
    }

    fn flags(&self, fetch: &Fetch) -> Flags {
        let mut flags = Flags::default();
        let mut keywords = Vec::new();
        for flag in fetch.flags() {
            match flag {
                Flag::Seen => flags.read = true,
                Flag::Answered => flags.answered = true,
                Flag::Flagged => flags.starred = true,
                Flag::Draft => flags.draft = true,
                Flag::Custom(name) if name.eq_ignore_ascii_case("$Forwarded") => {
                    flags.forwarded = true
                }
                Flag::Custom(name) => keywords.push(name.into_owned()),
                _ => {}
            }
        }
        // Without permission to create keywords, their absence says nothing about labels here.
        flags.keywords = self.selected.as_ref().is_some_and(|s| s.keywords).then_some(keywords);
        flags
    }

    async fn fetch(&mut self, set: &str, query: &str) -> Result<Vec<Fetch>> {
        let stream = self.session()?.uid_fetch(set, query).await.map_err(mail_error)?;
        stream.try_collect().await.map_err(mail_error)
    }

    /// Runs a command and collects the identifiers reported in COPYUID and APPENDUID.
    async fn command(&mut self, command: &str) -> Result<Vec<(u32, u32)>> {
        let session = self.session()?;
        let id = session.run_command(command).await.map_err(mail_error)?;
        Self::finish(session, &id).await
    }

    async fn finish(
        session: &mut Session<Stream>,
        id: &async_imap::imap_proto::RequestId,
    ) -> Result<Vec<(u32, u32)>> {
        let mut pairs = Vec::new();
        let mut collect = |code: &Option<ResponseCode<'_>>| match code {
            Some(ResponseCode::CopyUid(_, from, to)) => {
                let (from, to) = (uids::expand(from), uids::expand(to));
                if from.len() == to.len() {
                    pairs.extend(from.into_iter().zip(to));
                }
            }
            Some(ResponseCode::AppendUid(_, uid)) => {
                if let [UidSetMember::Uid(uid)] = uid[..] {
                    pairs.push((0, uid));
                }
            }
            _ => {}
        };
        loop {
            let response = session
                .read_response()
                .await?
                .ok_or_else(|| MailError::Network("the connection was lost".into()))?;
            match response.parsed() {
                Response::Done { tag, status, outcome } if tag == id => {
                    collect(&outcome.code);
                    let text = outcome.information.as_deref().unwrap_or("no reason given");
                    return match status {
                        Status::Ok => Ok(pairs),
                        Status::No => Err(refusal(&format!(
                            "code: {:?}, info: Some(\"{text}\")",
                            outcome.code
                        ))),
                        _ => Err(MailError::Protocol(text.to_owned())),
                    };
                }
                Response::Data { outcome, .. } => collect(&outcome.code),
                _ => {}
            }
        }
    }

    /// Waits inside IDLE. The session is put back unless the connection broke.
    async fn idle(&mut self, limit: Duration, stop: &Notify) -> Result<bool> {
        let session = self
            .session
            .take()
            .ok_or_else(|| MailError::Network("the connection was lost".into()))?;
        let mut handle = session.idle();
        handle.init().await.map_err(mail_error)?;
        let changed = {
            let (wait, _interrupt) = handle.wait_with_timeout(limit);
            tokio::select! {
                response = wait => matches!(response.map_err(mail_error)?, IdleResponse::NewData(_)),
                () = stop.notified() => false,
                // Servers that send "still here" would otherwise extend the wait for ever.
                () = tokio::time::sleep(limit) => false,
            }
        };
        let done = timeout(CONNECT_TIMEOUT, handle.done());
        let session =
            done.await.map_err(|_| MailError::Network("the server stopped answering".into()))?;
        self.session = Some(session.map_err(mail_error)?);
        Ok(changed)
    }
}

fn quote(name: &str) -> Result<String> {
    if name.contains(['\r', '\n', '\0']) {
        return Err(MailError::Refused("the name contains a character that is not allowed".into()));
    }
    Ok(format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\"")))
}

#[async_trait]
impl MailSession for ImapSession {
    fn capabilities(&self) -> Vec<String> {
        let mut all: Vec<_> = self.capabilities.iter().cloned().collect();
        all.sort_unstable();
        all
    }

    fn pushes(&self) -> bool {
        self.has("IDLE")
    }

    async fn mailboxes(&mut self) -> Result<Vec<RemoteMailbox>> {
        let session = self.session()?;
        let listed: Vec<_> = session
            .list(Some(""), Some("*"))
            .await
            .map_err(mail_error)?
            .try_collect()
            .await
            .map_err(mail_error)?;
        if let Some(delimiter) = listed.iter().find_map(|name| name.delimiter()) {
            self.delimiter = delimiter.to_owned();
        }
        let mut mailboxes: Vec<RemoteMailbox> = Vec::new();
        for name in &listed {
            let hidden = name.attributes().iter().any(|attribute| match attribute {
                NameAttribute::NoSelect => true,
                // Gmail's Important and Starred repeat messages from other mailboxes.
                NameAttribute::Flagged => true,
                NameAttribute::Extension(text) => {
                    text.eq_ignore_ascii_case("\\NonExistent")
                        || text.eq_ignore_ascii_case("\\Important")
                }
                _ => false,
            });
            if hidden {
                continue;
            }
            let role = name.attributes().iter().find_map(|attribute| match attribute {
                NameAttribute::All => Some(MailboxRole::All),
                NameAttribute::Archive => Some(MailboxRole::Archive),
                NameAttribute::Drafts => Some(MailboxRole::Drafts),
                NameAttribute::Junk => Some(MailboxRole::Junk),
                NameAttribute::Sent => Some(MailboxRole::Sent),
                NameAttribute::Trash => Some(MailboxRole::Trash),
                _ => None,
            });
            let decoded =
                if self.has("IMAP4REV1") { names::decode(name.name()) } else { name.name().into() };
            let path = match name.delimiter() {
                Some(delimiter) if delimiter != "/" => {
                    decoded.replace('/', "_").replace(delimiter, "/")
                }
                _ => decoded,
            };
            let role =
                if path.eq_ignore_ascii_case("inbox") { Some(MailboxRole::Inbox) } else { role };
            let path = if role == Some(MailboxRole::Inbox) { "Inbox".to_owned() } else { path };
            mailboxes.push(RemoteMailbox { remote_id: name.name().to_owned(), path, role });
        }
        // Guess the roles that the server did not assign.
        for index in 0..mailboxes.len() {
            if mailboxes[index].role.is_none()
                && let Some(role) = role_from_name(&mailboxes[index].path)
                && !mailboxes.iter().any(|mailbox| mailbox.role == Some(role))
            {
                mailboxes[index].role = Some(role);
            }
        }
        Ok(mailboxes)
    }

    async fn changes(
        &mut self,
        mailbox: &str,
        state: Option<&str>,
        known: &HashSet<String>,
    ) -> Result<Changes> {
        let info = self.select(mailbox).await?;
        if info.uid_validity.is_none() {
            return Err(MailError::Unsupported(
                "permanent message identifiers (UIDVALIDITY)".into(),
            ));
        }
        let now = State::of(&info);
        self.read.insert(mailbox.to_owned(), now.clone());
        let before: Option<State> = state.and_then(|state| serde_json::from_str(state).ok());
        let state = serde_json::to_string(&now).map_err(|e| MailError::Protocol(e.to_string()))?;
        if now.modseq.is_some() && now.next != 0 && before.as_ref() == Some(&now) {
            return Ok(Changes { state, ..Changes::default() });
        }

        let reset = before.as_ref().is_some_and(|before| before.validity != now.validity);
        let present = if info.exists == 0 {
            HashSet::new()
        } else {
            self.session()?.uid_search("UNDELETED").await.map_err(mail_error)?
        };
        let is_known = |uid: &u32| !reset && known.contains(&uid.to_string());
        let mut new: Vec<u32> = present.iter().copied().filter(|uid| !is_known(uid)).collect();
        new.sort_unstable_by(|a, b| b.cmp(a));
        let mut kept: Vec<u32> = present.iter().copied().filter(is_known).collect();
        kept.sort_unstable();
        let gone = if reset {
            Vec::new()
        } else {
            known
                .iter()
                .filter(|uid| uid.parse().is_ok_and(|uid| !present.contains(&uid)))
                .cloned()
                .collect()
        };

        let mut flags = Vec::new();
        let since = before.filter(|_| !reset).and_then(|before| before.modseq);
        match (since, now.modseq) {
            (Some(since), Some(current)) if since == current => {}
            (Some(since), Some(_)) if !kept.is_empty() => {
                for fetch in
                    self.fetch("1:*", &format!("(UID FLAGS) (CHANGEDSINCE {since})")).await?
                {
                    if let Some(uid) = fetch.uid.filter(is_known) {
                        flags.push((uid.to_string(), self.flags(&fetch)));
                    }
                }
            }
            _ => {
                for block in kept.chunks(FLAG_BLOCK) {
                    let range = format!("{}:{}", block[0], block[block.len() - 1]);
                    for fetch in self.fetch(&range, "(UID FLAGS)").await? {
                        if let Some(uid) = fetch.uid.filter(is_known) {
                            flags.push((uid.to_string(), self.flags(&fetch)));
                        }
                    }
                }
            }
        }
        Ok(Changes { reset, new: new.iter().map(u32::to_string).collect(), gone, flags, state })
    }

    async fn envelopes(&mut self, mailbox: &str, uids: &[String]) -> Result<Vec<Envelope>> {
        self.ensure_selected(mailbox).await?;
        let gmail = self.has("X-GM-EXT-1");
        let query = format!(
            "(UID FLAGS INTERNALDATE RFC822.SIZE{} BODY.PEEK[HEADER.FIELDS ({HEADER_FIELDS} {})])",
            if gmail { " X-GM-MSGID" } else { "" },
            velora_domain::SORTING_HEADERS.join(" "),
        );
        let fetched = self.fetch(&uids::set(uids), &query).await?;
        let mut envelopes: Vec<Envelope> = fetched
            .iter()
            .filter_map(|fetch| {
                let uid = fetch.uid?;
                let parsed = velora_message_parser::parse_headers(fetch.header()?);
                Some(Envelope {
                    remote_uid: uid.to_string(),
                    provider_id: fetch.gmail_msg_id().map(u64::to_string),
                    received_at: fetch
                        .internal_date()
                        .map_or(parsed.received_at, |date| date.timestamp_millis()),
                    size: u64::from(fetch.size.unwrap_or(0)),
                    flags: self.flags(fetch),
                    ..parsed
                })
            })
            .collect();
        envelopes.sort_by_key(|envelope| std::cmp::Reverse(envelope.received_at));
        Ok(envelopes)
    }

    async fn raw(&mut self, mailbox: &str, uid: &str) -> Result<Option<Vec<u8>>> {
        self.ensure_selected(mailbox).await?;
        let fetched = self.fetch(&uids::set(&[uid.to_owned()]), "(UID BODY.PEEK[])").await?;
        Ok(fetched.iter().find_map(|fetch| fetch.body().map(<[u8]>::to_vec)))
    }

    async fn set_flag(
        &mut self,
        mailbox: &str,
        uids: &[String],
        flag: &ServerFlag,
        on: bool,
    ) -> Result<()> {
        self.ensure_selected(mailbox).await?;
        let custom = matches!(flag, ServerFlag::Forwarded | ServerFlag::Keyword(_));
        if custom && !self.selected.as_ref().is_some_and(|s| s.keywords) {
            return Err(MailError::Unsupported("labels".into()));
        }
        let name = match flag {
            ServerFlag::Read => "\\Seen",
            ServerFlag::Starred => "\\Flagged",
            ServerFlag::Answered => "\\Answered",
            ServerFlag::Forwarded => "$Forwarded",
            ServerFlag::Keyword(name) => name,
        };
        let sign = if on { '+' } else { '-' };
        self.command(&format!("UID STORE {} {sign}FLAGS.SILENT ({name})", uids::set(uids))).await?;
        Ok(())
    }

    async fn move_to(
        &mut self,
        mailbox: &str,
        uids: &[String],
        target: &str,
    ) -> Result<HashMap<String, String>> {
        self.ensure_selected(mailbox).await?;
        let (set, target) = (uids::set(uids), quote(target)?);
        let pairs = if self.has("MOVE") {
            self.command(&format!("UID MOVE {set} {target}")).await?
        } else {
            let pairs = self.command(&format!("UID COPY {set} {target}")).await?;
            self.delete(mailbox, uids).await?;
            pairs
        };
        Ok(pairs.into_iter().map(|(from, to)| (from.to_string(), to.to_string())).collect())
    }

    async fn delete(&mut self, mailbox: &str, uids: &[String]) -> Result<()> {
        self.ensure_selected(mailbox).await?;
        let set = uids::set(uids);
        self.command(&format!("UID STORE {set} +FLAGS.SILENT (\\Deleted)")).await?;
        // Without UIDPLUS, expunging would also remove messages that another program marked. They
        // stay marked instead, which hides them here and everywhere else.
        if self.has("UIDPLUS") || !self.has("IMAP4REV1") {
            self.command(&format!("UID EXPUNGE {set}")).await?;
        }
        Ok(())
    }

    async fn append(&mut self, mailbox: &str, raw: &[u8]) -> Result<Option<String>> {
        use tokio::io::AsyncWriteExt;

        let command = format!("APPEND {} (\\Seen) {{{}}}", quote(mailbox)?, raw.len());
        let session = self.session()?;
        let id = session.run_command(&command).await.map_err(mail_error)?;
        loop {
            let response = session
                .read_response()
                .await?
                .ok_or_else(|| MailError::Network("the connection was lost".into()))?;
            match response.parsed() {
                Response::Continue { .. } => break,
                Response::Done { outcome, .. } => {
                    let text = outcome.information.as_deref().unwrap_or("no reason given");
                    return Err(MailError::Refused(text.to_owned()));
                }
                _ => {}
            }
        }
        let stream = session.get_mut();
        stream.write_all(raw).await?;
        stream.write_all(b"\r\n").await?;
        stream.flush().await?;
        let pairs = Self::finish(session, &id).await?;
        Ok(pairs.first().map(|(_, uid)| uid.to_string()))
    }

    async fn create_mailbox(&mut self, path: &str) -> Result<()> {
        let name = quote(&self.remote_path(path)?)?;
        self.command(&format!("CREATE {name}")).await?;
        // Some servers only list subscribed mailboxes in other programs.
        let _ = self.command(&format!("SUBSCRIBE {name}")).await;
        Ok(())
    }

    async fn rename_mailbox(&mut self, mailbox: &str, path: &str) -> Result<String> {
        self.selected = None;
        let name = self.remote_path(path)?;
        self.command(&format!("RENAME {} {}", quote(mailbox)?, quote(&name)?)).await?;
        Ok(name)
    }

    async fn delete_mailbox(&mut self, mailbox: &str) -> Result<()> {
        // A selected mailbox cannot be deleted on every server.
        if self.selected.as_ref().is_some_and(|selected| selected.name == mailbox) {
            self.select("INBOX").await?;
        }
        self.command(&format!("DELETE {}", quote(mailbox)?)).await?;
        Ok(())
    }

    async fn wait(&mut self, mailbox: &str, limit: Duration, stop: &Notify) -> Result<bool> {
        if !self.has("IDLE") {
            // No push: report a possible change when the time is up, so that the mailbox is read.
            return Ok(tokio::select! {
                () = tokio::time::sleep(limit.min(Duration::from_secs(120))) => true,
                () = stop.notified() => false,
            });
        }
        // Servers announce changes once. One that came while other commands ran would be missed, so
        // the mailbox is compared with what was read before waiting begins.
        let now = State::of(&self.select(mailbox).await?);
        if self.read.get(mailbox).is_some_and(|read| *read != now) {
            return Ok(true);
        }
        self.idle(limit, stop).await
    }

    async fn close(&mut self) {
        if let Some(mut session) = self.session.take() {
            let _ = timeout(Duration::from_secs(2), session.logout()).await;
        }
    }
}
