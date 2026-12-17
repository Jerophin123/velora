use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
    time::Duration,
};

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::Notify;
use velora_domain::{Address, Endpoint, Envelope, Flags, MailboxRole, RemoteMailbox};
use velora_protocol_core::{
    Changes, Credentials, MailError, MailSession, Result, SendError, ServerFlag, Tls,
};

use crate::client::{JmapClient, http_error};

/// Beyond this many changes, comparing everything is cheaper.
const MAX_CHANGES: usize = 5_000;
const ENVELOPE: [&str; 16] = [
    "id",
    "mailboxIds",
    "keywords",
    "receivedAt",
    "size",
    "messageId",
    "inReplyTo",
    "references",
    "from",
    "sender",
    "to",
    "cc",
    "bcc",
    "replyTo",
    "subject",
    "hasAttachment",
];

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Placement {
    id: String,
    mailbox_ids: HashMap<String, bool>,
    keywords: HashMap<String, bool>,
}

/// Changes to the whole account since some state.
struct Delta {
    state: String,
    /// `None` for destroyed messages.
    messages: HashMap<String, Option<Placement>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MailboxObject {
    id: String,
    name: String,
    parent_id: Option<String>,
    role: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Person {
    name: Option<String>,
    email: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EmailObject {
    id: String,
    keywords: HashMap<String, bool>,
    received_at: String,
    size: u64,
    message_id: Option<Vec<String>>,
    in_reply_to: Option<Vec<String>>,
    references: Option<Vec<String>>,
    from: Option<Vec<Person>>,
    sender: Option<Vec<Person>>,
    to: Option<Vec<Person>>,
    cc: Option<Vec<Person>>,
    bcc: Option<Vec<Person>>,
    reply_to: Option<Vec<Person>>,
    subject: Option<String>,
    #[serde(default)]
    has_attachment: bool,
    /// The headers asked for by name.
    #[serde(flatten)]
    headers: HashMap<String, Value>,
}

pub struct JmapSession {
    client: JmapClient,
    /// JMAP reports changes for the account, not per mailbox. One answer serves all mailboxes of a
    /// pass.
    deltas: HashMap<String, Option<Arc<Delta>>>,
    /// The state of the account when each mailbox was last read.
    read: HashMap<String, String>,
}

fn malformed(_: serde_json::Error) -> MailError {
    MailError::Protocol("the answer could not be read".into())
}

fn flags_of(keywords: &HashMap<String, bool>) -> Flags {
    let has = |name: &str| keywords.keys().any(|key| key.eq_ignore_ascii_case(name));
    let system = ["$seen", "$flagged", "$answered", "$forwarded", "$draft"];
    let others =
        keywords.keys().filter(|key| !system.iter().any(|name| key.eq_ignore_ascii_case(name)));
    Flags {
        read: has("$seen"),
        starred: has("$flagged"),
        answered: has("$answered"),
        forwarded: has("$forwarded"),
        draft: has("$draft"),
        keywords: Some(others.cloned().collect()),
    }
}

fn people(list: Option<Vec<Person>>) -> Vec<Address> {
    let each = list.unwrap_or_default().into_iter();
    each.map(|person| Address::new(person.name.unwrap_or_default(), person.email)).collect()
}

/// Milliseconds from an RFC 3339 time in UTC, such as `2026-03-01T09:00:00Z`.
fn time_ms(text: &str) -> Option<i64> {
    let number = |range: std::ops::Range<usize>| text.get(range)?.parse::<i64>().ok();
    let (year, month, day) = (number(0..4)?, number(5..7)?, number(8..10)?);
    let seconds = number(11..13)? * 3600 + number(14..16)? * 60 + number(17..19)?;
    Some(velora_domain::days_from_civil(year, month, day)? * 86_400_000 + seconds * 1000)
}

/// Fails if the server refused to change anything, other than because it is already gone.
fn confirm(answer: &Value, key: &str) -> Result<()> {
    let Some(refused) = answer[key].as_object() else { return Ok(()) };
    match refused.values().find(|reason| reason["type"] != "notFound") {
        None => Ok(()),
        Some(reason) => Err(MailError::Refused(
            reason["description"]
                .as_str()
                .or(reason["type"].as_str())
                .unwrap_or("no reason given")
                .to_owned(),
        )),
    }
}

impl JmapSession {
    pub async fn connect(
        tls: &Tls,
        endpoint: &Endpoint,
        credentials: &Credentials,
    ) -> Result<Self> {
        Ok(Self {
            client: JmapClient::connect(tls, endpoint, credentials).await?,
            deltas: HashMap::new(),
            read: HashMap::new(),
        })
    }

    async fn get_mailboxes(&self) -> Result<Vec<MailboxObject>> {
        let mut answer = self
            .client
            .one(
                "Mailbox/get",
                json!({ "ids": null, "properties": ["id", "name", "parentId", "role"] }),
            )
            .await?;
        serde_json::from_value(answer["list"].take()).map_err(malformed)
    }

    fn path(mailbox: &MailboxObject, all: &[MailboxObject]) -> String {
        let mut names = vec![mailbox.name.replace('/', "_")];
        let mut parent = mailbox.parent_id.as_deref();
        // The limit guards against a server that reports a cycle.
        while let (Some(id), true) = (parent, names.len() < 32) {
            let Some(mailbox) = all.iter().find(|mailbox| mailbox.id == id) else { break };
            names.push(mailbox.name.replace('/', "_"));
            parent = mailbox.parent_id.as_deref();
        }
        names.reverse();
        names.join("/")
    }

    /// The parent's identifier and the last name of a path.
    async fn locate(&self, path: &str) -> Result<(Option<String>, String)> {
        let Some((parent, name)) = path.rsplit_once('/') else {
            return Ok((None, path.to_owned()));
        };
        let all = self.get_mailboxes().await?;
        let parent = all
            .iter()
            .find(|mailbox| Self::path(mailbox, &all) == parent)
            .ok_or_else(|| MailError::Refused(format!("there is no mailbox “{parent}”")))?;
        Ok((Some(parent.id.clone()), name.to_owned()))
    }

    /// Account-wide changes since a state, or `None` if the server cannot tell.
    async fn delta(&mut self, since: &str) -> Result<Option<Arc<Delta>>> {
        if let Some(delta) = self.deltas.get(since) {
            return Ok(delta.clone());
        }
        let delta = self.fetch_delta(since).await?.map(Arc::new);
        self.deltas.insert(since.to_owned(), delta.clone());
        Ok(delta)
    }

    async fn fetch_delta(&self, since: &str) -> Result<Option<Delta>> {
        let mut state = since.to_owned();
        let mut messages = HashMap::new();
        let mut changed: HashSet<String> = HashSet::new();
        loop {
            let answer =
                match self.client.one("Email/changes", json!({ "sinceState": state })).await {
                    Err(MailError::Refused(kind)) if kind == "cannotCalculateChanges" => {
                        return Ok(None);
                    }
                    other => other?,
                };
            let ids = |key: &str| {
                let list = answer[key].as_array().into_iter().flatten();
                list.filter_map(|id| id.as_str().map(str::to_owned)).collect::<Vec<_>>()
            };
            changed.extend(ids("created"));
            changed.extend(ids("updated"));
            for id in ids("destroyed") {
                changed.remove(&id);
                messages.insert(id, None);
            }
            let next = answer["newState"].as_str().unwrap_or_default().to_owned();
            let more = answer["hasMoreChanges"].as_bool().unwrap_or(false) && next != state;
            state = next;
            if changed.len() + messages.len() > MAX_CHANGES {
                return Ok(None);
            }
            if !more {
                break;
            }
        }
        let changed: Vec<String> = changed.into_iter().collect();
        for placement in self.placements(&changed).await? {
            messages.insert(placement.id.clone(), Some(placement));
        }
        Ok(Some(Delta { state, messages }))
    }

    async fn placements(&self, ids: &[String]) -> Result<Vec<Placement>> {
        let mut all = Vec::with_capacity(ids.len());
        for ids in ids.chunks(self.client.batch) {
            let query = json!({ "ids": ids, "properties": ["id", "mailboxIds", "keywords"] });
            let mut answer = self.client.one("Email/get", query).await?;
            all.extend(
                serde_json::from_value::<Vec<Placement>>(answer["list"].take())
                    .map_err(malformed)?,
            );
        }
        Ok(all)
    }

    async fn compare_everything(&self, mailbox: &str, known: &HashSet<String>) -> Result<Changes> {
        // Taken first, so that anything arriving meanwhile is reported again next time.
        let state =
            self.client.one("Email/get", json!({ "ids": [], "properties": ["id"] })).await?;
        let state = state["state"].as_str().unwrap_or_default().to_owned();
        let mut present: Vec<String> = Vec::new();
        loop {
            let answer = self
                .client
                .one(
                    "Email/query",
                    json!({
                        "filter": { "inMailbox": mailbox },
                        "sort": [{ "property": "receivedAt", "isAscending": false }],
                        "position": present.len(),
                        "limit": 1000,
                    }),
                )
                .await?;
            let ids: Vec<String> =
                serde_json::from_value(answer["ids"].clone()).map_err(malformed)?;
            if ids.is_empty() {
                break;
            }
            present.extend(ids);
        }
        let set: HashSet<&String> = present.iter().collect();
        let gone = known.iter().filter(|id| !set.contains(id)).cloned().collect();
        let kept: Vec<String> = present.iter().filter(|id| known.contains(*id)).cloned().collect();
        let flags = self.placements(&kept).await?;
        let mut seen = HashSet::new();
        Ok(Changes {
            reset: false,
            gone,
            flags: flags.into_iter().map(|p| (p.id, flags_of(&p.keywords))).collect(),
            // Paging can repeat an entry when mail arrives in between.
            new: present
                .into_iter()
                .filter(|id| !known.contains(id) && seen.insert(id.clone()))
                .collect(),
            state,
        })
    }

    async fn update(&mut self, uids: &[String], patch: &Value) -> Result<()> {
        self.deltas.clear();
        for ids in uids.chunks(self.client.batch) {
            let update: serde_json::Map<_, _> =
                ids.iter().map(|id| (id.clone(), patch.clone())).collect();
            confirm(
                &self.client.one("Email/set", json!({ "update": update })).await?,
                "notUpdated",
            )?;
        }
        Ok(())
    }

    async fn import(&mut self, raw: &[u8], mailbox: &str, keywords: Value) -> Result<String> {
        self.deltas.clear();
        let blob = self.client.upload(raw).await?;
        let email =
            json!({ "blobId": blob, "mailboxIds": { mailbox: true }, "keywords": keywords });
        let answer = self.client.one("Email/import", json!({ "emails": { "e": email } })).await?;
        confirm(&answer, "notCreated")?;
        let id = answer["created"]["e"]["id"].as_str();
        id.map(str::to_owned)
            .ok_or_else(|| MailError::Protocol("the message was not stored".into()))
    }

    /// Sends a message. The server keeps the copy in the sent mailbox.
    pub async fn send(
        &mut self,
        from: &str,
        recipients: &[String],
        raw: &[u8],
    ) -> Result<(), SendError> {
        let identities = self.client.one("Identity/get", json!({ "ids": null })).await?;
        let identities = identities["list"].as_array().cloned().unwrap_or_default();
        let domain = from.rsplit_once('@').map_or("", |(_, domain)| domain).to_lowercase();
        let matches = |identity: &&Value, wanted: &str| {
            identity["email"].as_str().is_some_and(|email| email.eq_ignore_ascii_case(wanted))
        };
        let identity = identities
            .iter()
            .find(|identity| matches(identity, from))
            .or_else(|| {
                identities.iter().find(|identity| matches(identity, &format!("*@{domain}")))
            })
            .and_then(|identity| identity["id"].as_str())
            .ok_or_else(|| MailError::Refused(format!("this account may not send as {from}")))?
            .to_owned();
        let mailboxes = self.get_mailboxes().await?;
        let role = |role: &str| {
            mailboxes.iter().find(|m| m.role.as_deref() == Some(role)).map(|m| m.id.clone())
        };
        let drafts = role("drafts").or(role("sent")).ok_or_else(|| {
            MailError::Unsupported("sending without a drafts or sent mailbox".into())
        })?;
        let sent = role("sent").unwrap_or_else(|| drafts.clone());

        let email = self.import(raw, &drafts, json!({ "$seen": true, "$draft": true })).await?;
        let recipients: Vec<Value> =
            recipients.iter().map(|email| json!({ "email": email })).collect();
        let mut on_success = json!({ "keywords/$draft": null });
        if sent != drafts {
            on_success[format!("mailboxIds/{drafts}")] = Value::Null;
            on_success[format!("mailboxIds/{sent}")] = json!(true);
        }
        let submission = json!({
            "create": { "s": {
                "emailId": email,
                "identityId": identity,
                "envelope": { "mailFrom": { "email": from }, "rcptTo": recipients },
            } },
            "onSuccessUpdateEmail": { "#s": on_success },
        });
        let refused = match self.client.one("EmailSubmission/set", submission).await {
            Ok(answer) => match confirm(&answer, "notCreated") {
                Ok(()) if answer["created"]["s"].is_object() => return Ok(()),
                Ok(()) => return Err(SendError::Uncertain),
                Err(error) => error,
            },
            // The server answered, so it did not send.
            Err(error @ (MailError::Refused(_) | MailError::Auth(_))) => error,
            Err(_) => return Err(SendError::Uncertain),
        };
        let _ = self.client.one("Email/set", json!({ "destroy": [email] })).await;
        Err(refused.into())
    }
}

#[async_trait]
impl MailSession for JmapSession {
    fn capabilities(&self) -> Vec<String> {
        self.client.capabilities()
    }

    fn pushes(&self) -> bool {
        self.client.pushes()
    }

    async fn mailboxes(&mut self) -> Result<Vec<RemoteMailbox>> {
        self.deltas.clear();
        let all = self.get_mailboxes().await?;
        Ok(all
            .iter()
            .map(|mailbox| RemoteMailbox {
                remote_id: mailbox.id.clone(),
                path: Self::path(mailbox, &all),
                role: mailbox.role.as_deref().and_then(MailboxRole::parse),
            })
            .collect())
    }

    async fn changes(
        &mut self,
        mailbox: &str,
        state: Option<&str>,
        known: &HashSet<String>,
    ) -> Result<Changes> {
        let delta = match state {
            Some(state) => self.delta(state).await?,
            None => None,
        };
        let Some(delta) = delta else {
            let changes = self.compare_everything(mailbox, known).await?;
            self.read.insert(mailbox.to_owned(), changes.state.clone());
            return Ok(changes);
        };
        self.read.insert(mailbox.to_owned(), delta.state.clone());
        let mut changes = Changes { state: delta.state.clone(), ..Changes::default() };
        for (id, placement) in &delta.messages {
            let here =
                placement.as_ref().filter(|placement| placement.mailbox_ids.contains_key(mailbox));
            match (here, known.contains(id)) {
                (Some(placement), true) => {
                    changes.flags.push((id.clone(), flags_of(&placement.keywords)))
                }
                (Some(_), false) => changes.new.push(id.clone()),
                (None, true) => changes.gone.push(id.clone()),
                (None, false) => {}
            }
        }
        Ok(changes)
    }

    async fn envelopes(&mut self, _mailbox: &str, uids: &[String]) -> Result<Vec<Envelope>> {
        let mut envelopes = Vec::with_capacity(uids.len());
        let headers =
            velora_domain::SORTING_HEADERS.iter().map(|name| format!("header:{name}:asRaw"));
        let properties: Vec<String> =
            ENVELOPE.iter().map(|name| (*name).to_owned()).chain(headers).collect();
        for ids in uids.chunks(self.client.batch) {
            let wanted = json!({ "ids": ids, "properties": &properties });
            let mut answer = self.client.one("Email/get", wanted).await?;
            let emails: Vec<EmailObject> =
                serde_json::from_value(answer["list"].take()).map_err(malformed)?;
            for email in emails {
                let mut references = email.references.unwrap_or_default();
                for id in email.in_reply_to.unwrap_or_default() {
                    if !references.contains(&id) {
                        references.push(id);
                    }
                }
                let list = velora_domain::ListInfo::read(|name| {
                    let value = email.headers.get(&format!("header:{name}:asRaw"))?;
                    value.as_str().map(str::to_owned)
                });
                let from = people(email.from).into_iter().next();
                envelopes.push(Envelope {
                    remote_uid: email.id.clone(),
                    provider_id: Some(email.id),
                    message_id: email.message_id.and_then(|ids| ids.into_iter().next()),
                    references,
                    subject: email.subject.unwrap_or_default().replace(char::is_control, " "),
                    from: from
                        .or_else(|| people(email.sender).into_iter().next())
                        .unwrap_or_default(),
                    to: people(email.to),
                    cc: people(email.cc),
                    bcc: people(email.bcc),
                    reply_to: people(email.reply_to),
                    received_at: time_ms(&email.received_at).unwrap_or_else(velora_domain::now_ms),
                    size: email.size,
                    flags: flags_of(&email.keywords),
                    has_attachments: email.has_attachment,
                    list,
                });
            }
        }
        envelopes.sort_by_key(|envelope| std::cmp::Reverse(envelope.received_at));
        Ok(envelopes)
    }

    async fn raw(&mut self, _mailbox: &str, uid: &str) -> Result<Option<Vec<u8>>> {
        let answer =
            self.client.one("Email/get", json!({ "ids": [uid], "properties": ["blobId"] })).await?;
        match answer["list"][0]["blobId"].as_str() {
            Some(blob) => Ok(Some(self.client.download(blob).await?)),
            None => Ok(None),
        }
    }

    async fn set_flag(
        &mut self,
        _mailbox: &str,
        uids: &[String],
        flag: &ServerFlag,
        on: bool,
    ) -> Result<()> {
        let name = match flag {
            ServerFlag::Read => "$seen",
            ServerFlag::Starred => "$flagged",
            ServerFlag::Answered => "$answered",
            ServerFlag::Forwarded => "$forwarded",
            ServerFlag::Keyword(name) => name,
        };
        let pointer = format!("keywords/{}", name.replace('~', "~0").replace('/', "~1"));
        self.update(uids, &json!({ pointer: if on { json!(true) } else { Value::Null } })).await
    }

    async fn move_to(
        &mut self,
        mailbox: &str,
        uids: &[String],
        target: &str,
    ) -> Result<HashMap<String, String>> {
        let patch =
            json!({ format!("mailboxIds/{mailbox}"): null, format!("mailboxIds/{target}"): true });
        self.update(uids, &patch).await?;
        Ok(uids.iter().map(|uid| (uid.clone(), uid.clone())).collect())
    }

    async fn delete(&mut self, _mailbox: &str, uids: &[String]) -> Result<()> {
        self.deltas.clear();
        for ids in uids.chunks(self.client.batch) {
            confirm(
                &self.client.one("Email/set", json!({ "destroy": ids })).await?,
                "notDestroyed",
            )?;
        }
        Ok(())
    }

    async fn append(&mut self, mailbox: &str, raw: &[u8]) -> Result<Option<String>> {
        self.import(raw, mailbox, json!({ "$seen": true })).await.map(Some)
    }

    async fn create_mailbox(&mut self, path: &str) -> Result<()> {
        let (parent, name) = self.locate(path).await?;
        let create = json!({ "create": { "m": { "name": name, "parentId": parent } } });
        confirm(&self.client.one("Mailbox/set", create).await?, "notCreated")
    }

    async fn rename_mailbox(&mut self, mailbox: &str, path: &str) -> Result<String> {
        let (parent, name) = self.locate(path).await?;
        let update = json!({ "update": { mailbox: { "name": name, "parentId": parent } } });
        confirm(&self.client.one("Mailbox/set", update).await?, "notUpdated")?;
        Ok(mailbox.to_owned())
    }

    async fn delete_mailbox(&mut self, mailbox: &str) -> Result<()> {
        self.deltas.clear();
        let destroy = json!({ "destroy": [mailbox], "onDestroyRemoveEmails": true });
        confirm(&self.client.one("Mailbox/set", destroy).await?, "notDestroyed")
    }

    async fn wait(&mut self, mailbox: &str, limit: Duration, stop: &Notify) -> Result<bool> {
        self.deltas.clear();
        let Some(mut events) = self.client.events().await? else {
            return Ok(tokio::select! {
                () = tokio::time::sleep(limit.min(Duration::from_secs(120))) => true,
                () = stop.notified() => false,
            });
        };
        // Only what happens from here on is announced. What came before is found by comparing.
        let now = self.client.one("Email/get", json!({ "ids": [] })).await?;
        let now = now["state"].as_str().unwrap_or_default();
        if self.read.get(mailbox).is_some_and(|read| read != now) {
            return Ok(true);
        }
        let listen = async {
            let mut tail = Vec::new();
            // The server closes the stream after the first state change.
            while let Some(chunk) = events.chunk().await.map_err(http_error)? {
                tail.extend_from_slice(&chunk);
                if tail.windows(12).any(|window| window == b"event: state") {
                    return Ok(true);
                }
                let keep = tail.len().saturating_sub(32);
                tail.drain(..keep);
            }
            Ok(false)
        };
        tokio::select! {
            changed = listen => changed,
            () = stop.notified() => Ok(false),
            () = tokio::time::sleep(limit) => Ok(false),
        }
    }

    async fn close(&mut self) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_times_and_paths() {
        assert_eq!(time_ms("2026-03-01T09:00:00Z"), Some(1_772_355_600_000));
        assert_eq!(time_ms("nonsense"), None);
        let mailbox = |id: &str, name: &str, parent: Option<&str>| MailboxObject {
            id: id.into(),
            name: name.into(),
            parent_id: parent.map(Into::into),
            role: None,
        };
        let all = [
            mailbox("a", "Work", None),
            mailbox("b", "A/B", Some("a")),
            mailbox("c", "x", Some("c")),
        ];
        assert_eq!(JmapSession::path(&all[1], &all), "Work/A_B");
        // A cycle must end.
        assert!(JmapSession::path(&all[2], &all).starts_with("x/x"));
    }
}
