use std::path::{Path, PathBuf};

use url::Url;
use velora_domain::{
    AccountId, Address, AttachmentId, BodyState, ComposeKind, Draft, DraftAttachment, DraftContent,
    DraftId, DraftState, Identity, MessageDetail, MessageId, now_ms,
};
use velora_mime_engine::{Content, File, Headers};
use velora_security::pgp;

use crate::{ErrorKind, Result, ServiceError, Services};

/// Many servers refuse more than this. Encoding adds a third.
const MAX_ATTACHMENTS: u64 = 35 * 1024 * 1024;

/// Formatting that plain text cannot show.
const RICH: &[&str] = &[
    "<strong",
    "<em",
    "<u>",
    "<s>",
    "<a ",
    "<ul",
    "<ol",
    "<h",
    "<blockquote",
    "<code",
    "<pre",
    "<b>",
    "<i>",
];

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn paragraphs(text: &str) -> String {
    text.trim().lines().map(|line| format!("<p>{}</p>", escape(line.trim_end()))).collect()
}

/// Mail programs put space around paragraphs and drop empty ones. The editor does neither.
fn as_written(html: &str) -> String {
    html.replace("<p></p>", "<p><br></p>").replace("<p>", "<p style=\"margin:0\">")
}

fn prefixed(prefix: &str, subject: &str) -> String {
    let known: &[&str] =
        if prefix == "Re: " { &["re:", "aw:", "sv:"] } else { &["fwd:", "fw:", "wg:"] };
    let lower = subject.trim_start().to_lowercase();
    if known.iter().any(|known| lower.starts_with(known)) {
        subject.to_owned()
    } else {
        format!("{prefix}{subject}")
    }
}

fn display(address: &Address) -> String {
    if address.name.is_empty() {
        address.email.clone()
    } else {
        format!("{} <{}>", address.name, address.email)
    }
}

fn too_large() -> ServiceError {
    ServiceError::invalid("Attachments can be 35 MB in total.")
}

/// What became of an answer that was typed outside the main window.
#[derive(Debug, PartialEq, Eq)]
pub enum QuickReply {
    /// It is in the outbox.
    Queued,
    /// It is kept as a draft, because someone should look at it first.
    Review(DraftId),
}

impl Services {
    /// Answers with a few words, from a notification. Nothing that was typed gets lost: what cannot
    /// be sent as it is stays a draft. `send_at` leaves time to take it back.
    pub async fn quick_reply(
        &self,
        id: &MessageId,
        text: &str,
        when: &str,
        send_at: Option<i64>,
    ) -> Result<QuickReply> {
        let message = self.message_summary(id).await?;
        let reply = self.draft_create(ComposeKind::Reply, Some(id), None, when).await;
        let (draft, complete) = match reply {
            Ok(draft) => (draft, true),
            Err(error) => {
                tracing::warn!(%error, "a reply could not quote its message");
                let account = Some(&message.account_id);
                let mut draft = self.draft_create(ComposeKind::New, None, account, when).await?;
                draft.content.to = vec![message.from.clone()];
                draft.content.subject = prefixed("Re: ", &message.subject);
                (draft, false)
            }
        };
        let mut content = draft.content;
        content.html = format!("{}{}", paragraphs(text), content.html);
        // The notification named the sender. A message can ask for answers to go somewhere else.
        let expected = matches!(content.to.as_slice(), [to]
            if to.email.eq_ignore_ascii_case(&message.from.email));
        self.draft_save(&draft.id, content).await?;
        if !complete || !expected || text.trim().is_empty() {
            return Ok(QuickReply::Review(draft.id));
        }
        match self.draft_send(&draft.id, send_at).await {
            Ok(()) => Ok(QuickReply::Queued),
            Err(error) => {
                tracing::warn!(%error, "a reply from a notification was kept as a draft");
                Ok(QuickReply::Review(draft.id))
            }
        }
    }

    /// Starts a message. Replies and forwards take recipients, subject, quote and attachments from
    /// their source. `when` is the source's date as the person reads it.
    pub async fn draft_create(
        &self,
        kind: ComposeKind,
        source: Option<&MessageId>,
        account: Option<&AccountId>,
        when: &str,
    ) -> Result<Draft> {
        let identities = self.db.identities().await?;
        let mine = |address: &Address| {
            identities.iter().any(|i| i.email.eq_ignore_ascii_case(&address.email))
        };
        let source = match source {
            Some(id) => Some(self.message_open(id).await?.detail),
            None => None,
        };
        let account = source.as_ref().map(|s| &s.summary.account_id).or(account);
        let candidates: Vec<&Identity> = identities
            .iter()
            .filter(|i| account.is_none_or(|account| i.account_id == *account))
            .collect();
        let addressed = source.as_ref().and_then(|source| {
            let people: Vec<&Address> = source.summary.to.iter().chain(&source.cc).collect();
            candidates
                .iter()
                .find(|i| people.iter().any(|p| p.email.eq_ignore_ascii_case(&i.email)))
        });
        let identity = addressed
            .or_else(|| candidates.iter().find(|i| i.is_default))
            .or_else(|| candidates.first())
            .ok_or_else(|| ServiceError::invalid("Add an account before writing a message."))?;

        let mut content = DraftContent {
            identity_id: identity.id.clone(),
            to: Vec::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            subject: String::new(),
            html: match paragraphs(&identity.signature) {
                signature if signature.is_empty() => "<p></p>".to_owned(),
                // A line to write on and an empty one above the signature.
                signature => format!("<p></p><p></p>{signature}"),
            },
            text: String::new(),
            sign: false,
            encrypt: false,
            follow_up_at: None,
        };
        let mut attachments = Vec::new();
        if let Some(source) = &source {
            fill(&mut content, kind, source, when, mine);
            // Answering an encrypted message in the clear would reveal it.
            content.encrypt = source.crypto.as_ref().is_some_and(|crypto| crypto.encrypted);
            if kind == ComposeKind::Forward {
                attachments.extend(source.attachments.iter().filter(|a| !a.inline));
            }
        }
        content.text = velora_message_parser::html_to_text(&content.html);
        let draft = Draft {
            id: DraftId::new(),
            account_id: identity.account_id.clone(),
            kind,
            source_id: source.as_ref().map(|source| source.summary.id.clone()),
            content,
            attachments: Vec::new(),
            state: DraftState::Editing,
            error: None,
            send_at: None,
            updated_at: now_ms(),
        };
        self.db.draft_save(&draft).await?;
        for attachment in attachments {
            let file = self.attachment_file(&attachment.id).await?;
            self.attach(&draft.id, file.name, file.mime, &file.data).await?;
        }
        Ok(self.db.draft(&draft.id).await?)
    }

    /// Starts a message from a `mailto:` link. Links can fill in text but never attachments.
    pub async fn draft_from_link(&self, link: &str) -> Result<Draft> {
        let url = Url::parse(link).ok().filter(|url| url.scheme() == "mailto");
        let url = url.ok_or_else(|| ServiceError::invalid("This is not an email link."))?;
        let mut draft = self.draft_create(ComposeKind::New, None, None, "").await?;
        // In mail links a plus is a plus, unlike in web forms.
        let query =
            format!("to={}&{}", url.path(), url.query().unwrap_or_default()).replace('+', "%2B");
        for (name, value) in url::form_urlencoded::parse(query.as_bytes()) {
            let people = || {
                let addresses = value.split(',').map(|email| Address::new("", email.trim()));
                addresses.filter(|a| a.validate().is_ok()).collect::<Vec<_>>()
            };
            match name.to_lowercase().as_str() {
                "to" => draft.content.to.extend(people()),
                "cc" => draft.content.cc.extend(people()),
                "subject" => draft.content.subject = value.replace(char::is_control, " "),
                "body" => {
                    draft.content.html = format!("{}{}", paragraphs(&value), draft.content.html)
                }
                _ => {}
            }
        }
        self.draft_save(&draft.id, draft.content).await
    }

    pub async fn drafts(&self) -> Result<Vec<Draft>> {
        Ok(self.db.drafts().await?)
    }

    pub async fn draft(&self, id: &DraftId) -> Result<Draft> {
        Ok(self.db.draft(id).await?)
    }

    /// Stores what has been written. Incomplete recipients are fine until the message is sent.
    pub async fn draft_save(&self, id: &DraftId, mut content: DraftContent) -> Result<Draft> {
        let mut draft = self.db.draft(id).await?;
        draft.account_id = self.db.identity(&content.identity_id).await?.account_id;
        // A message without HTML is plain text, exactly as it was typed.
        if !content.html.is_empty() {
            content.html = velora_message_parser::sanitize_outgoing(&content.html);
            content.text = velora_message_parser::html_to_text(&content.html);
        }
        draft.content = content;
        self.db.draft_save(&draft).await?;
        Ok(self.db.draft(id).await?)
    }

    async fn attach(&self, draft: &DraftId, name: String, mime: String, data: &[u8]) -> Result<()> {
        let present: u64 = self.db.draft(draft).await?.attachments.iter().map(|a| a.size).sum();
        if present + data.len() as u64 > MAX_ATTACHMENTS {
            return Err(too_large());
        }
        let file = DraftAttachment { id: AttachmentId::new(), name, mime, size: data.len() as u64 };
        let path = self.files.draft_attachment(&file.id);
        self.files.write(&path, data).await?;
        if let Err(error) = self.db.draft_attachment_add(draft, &file).await {
            self.files.remove(&path).await;
            return Err(error.into());
        }
        Ok(())
    }

    /// Copies files that the person chose into a draft.
    pub async fn draft_attach(&self, id: &DraftId, paths: &[PathBuf]) -> Result<Draft> {
        for path in paths {
            let unreadable =
                |_| ServiceError::invalid(format!("“{}” could not be read.", file_name(path)));
            let facts = tokio::fs::metadata(path).await.map_err(unreadable)?;
            if !facts.is_file() {
                return Err(ServiceError::invalid("Folders cannot be attached."));
            }
            if facts.len() > MAX_ATTACHMENTS {
                return Err(too_large());
            }
            let data = tokio::fs::read(path).await.map_err(unreadable)?;
            let mime = mime_guess::from_path(path).first_or_octet_stream().essence_str().to_owned();
            self.attach(id, file_name(path), mime, &data).await?;
        }
        Ok(self.db.draft(id).await?)
    }

    pub async fn draft_detach(&self, id: &DraftId, attachment: &AttachmentId) -> Result<Draft> {
        // The identifier becomes part of a path, so it must be one that exists.
        if self.db.draft(id).await?.attachments.iter().any(|known| known.id == *attachment) {
            self.db.draft_attachment_remove(attachment).await?;
            self.files.remove(&self.files.draft_attachment(attachment)).await;
        }
        Ok(self.db.draft(id).await?)
    }

    pub async fn draft_delete(&self, id: &DraftId) -> Result<()> {
        let draft = self.db.draft(id).await?;
        for attachment in self.db.draft_delete(&draft.id).await? {
            self.files.remove(&self.files.draft_attachment(&attachment)).await;
        }
        self.files.remove(&self.files.outgoing(&draft.id)).await;
        self.engine.outbox_changed(&draft.account_id);
        Ok(())
    }

    /// Finishes a message and puts it in the outbox. It leaves at `send_at`, or as soon as possible.
    pub async fn draft_send(&self, id: &DraftId, send_at: Option<i64>) -> Result<()> {
        let draft = self.db.draft(id).await?;
        if matches!(draft.state, DraftState::Queued | DraftState::Sending) {
            return Err(ServiceError::new(
                ErrorKind::Busy,
                "This message is already in the outbox.",
            ));
        }
        draft.content.validate_for_sending()?;
        let send_at = send_at.unwrap_or(0).max(now_ms());
        if draft.content.follow_up_at.is_some_and(|at| at <= send_at) {
            return Err(ServiceError::invalid(
                "The reminder has to be later than the message itself.",
            ));
        }
        let raw = self.build(&draft, send_at).await?;
        self.files.write(&self.files.outgoing(&draft.id), &raw).await?;
        self.db.draft_queue(&draft.id, Some(send_at)).await?;
        self.engine.outbox_changed(&draft.account_id);
        Ok(())
    }

    /// Takes a message back out of the outbox, if it has not left yet.
    pub async fn draft_unsend(&self, id: &DraftId) -> Result<Draft> {
        let draft = self.db.draft(id).await?;
        self.db.draft_queue(&draft.id, None).await?;
        self.files.remove(&self.files.outgoing(&draft.id)).await;
        self.engine.outbox_changed(&draft.account_id);
        Ok(self.db.draft(id).await?)
    }

    async fn build(&self, draft: &Draft, date_ms: i64) -> Result<Vec<u8>> {
        let content = &draft.content;
        let identity = self.db.identity(&content.identity_id).await?;
        let (mut in_reply_to, mut references) = (None, Vec::new());
        // A forwarded message starts a new conversation for the one who receives it.
        if matches!(draft.kind, ComposeKind::Reply | ComposeKind::ReplyAll)
            && let Some(source) = &draft.source_id
            && let Ok(facts) = self.db.message_facts(source).await
        {
            references = facts.references;
            if let Some(id) = facts.message_id {
                references.retain(|known| *known != id);
                references.push(id.clone());
                in_reply_to = Some(id);
            }
        }
        let mut files = Vec::new();
        for attachment in &draft.attachments {
            let data = self.files.read(&self.files.draft_attachment(&attachment.id)).await?;
            files.push(File { name: attachment.name.clone(), mime: attachment.mime.clone(), data });
        }
        let html =
            RICH.iter().any(|tag| content.html.contains(tag)).then(|| as_written(&content.html));
        let text = content.text.clone();
        let mut entity = velora_mime_engine::entity(Content { text, html, files });
        if content.sign || content.encrypt {
            entity = self.protect(content, &identity, &entity).await?;
        }
        let headers = Headers {
            from: identity.address(),
            to: content.to.clone(),
            cc: content.cc.clone(),
            subject: content.subject.clone(),
            message_id: velora_mime_engine::new_message_id(&identity.email),
            date_ms,
            in_reply_to,
            references,
        };
        Ok(velora_mime_engine::message(&headers, &entity))
    }

    async fn protect(
        &self,
        content: &DraftContent,
        identity: &Identity,
        entity: &[u8],
    ) -> Result<Vec<u8>> {
        let signer = match content.sign {
            true => Some(self.private_key_of(&identity.email).await?),
            false => None,
        };
        if !content.encrypt {
            let Some(signer) = &signer else { return Ok(entity.to_vec()) };
            let signature = pgp::sign(entity, signer)?;
            return Ok(velora_mime_engine::pgp_signed(entity, &signature, pgp::SIGNATURE_DIGEST));
        }
        let certificates = self.certificates().await?;
        let people =
            content.recipients().map(|person| (&person.email, content.bcc.contains(person)));
        let mut recipients = Vec::new();
        // The sender is included, to be able to read the copy that is kept.
        for (email, hidden) in people.chain([(&identity.email, false)]) {
            let key = certificates.iter().find(|key| {
                key.is_usable()
                    && key.users().iter().any(|user| user.email.eq_ignore_ascii_case(email))
            });
            let key = key.ok_or_else(|| {
                let message = format!("There is no usable OpenPGP key for {email}.");
                ServiceError::new(ErrorKind::Crypto, message)
            })?;
            recipients.push(pgp::Recipient { certificate: key.clone(), hidden });
        }
        Ok(velora_mime_engine::pgp_encrypted(&pgp::encrypt(entity, &recipients, signer.as_ref())?))
    }
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    velora_storage::safe_file_name(&name)
}

fn fill(
    content: &mut DraftContent,
    kind: ComposeKind,
    source: &MessageDetail,
    when: &str,
    mine: impl Fn(&Address) -> bool,
) {
    let summary = &source.summary;
    let present = source.body == BodyState::Present;
    let quote = paragraphs(if present { &source.text } else { &summary.preview });
    match kind {
        ComposeKind::New => {}
        ComposeKind::Reply | ComposeKind::ReplyAll => {
            content.subject = prefixed("Re: ", &summary.subject);
            let answer = match source.reply_to.is_empty() {
                true => vec![summary.from.clone()],
                false => source.reply_to.clone(),
            };
            // Answering one's own message continues to the same people.
            content.to = if answer.iter().all(&mine) { summary.to.clone() } else { answer };
            if kind == ComposeKind::ReplyAll {
                let others = summary.to.iter().chain(&source.cc).filter(|a| !mine(a));
                content.cc = others
                    .filter(|a| {
                        !content.to.iter().any(|to| to.email.eq_ignore_ascii_case(&a.email))
                    })
                    .cloned()
                    .collect();
            }
            let intro = escape(&format!("On {when}, {} wrote:", display(&summary.from)));
            content.html += &format!("<p></p><p>{intro}</p><blockquote>{quote}</blockquote>");
        }
        ComposeKind::Forward => {
            content.subject = prefixed("Fwd: ", &summary.subject);
            let to = summary.to.iter().map(display).collect::<Vec<_>>().join(", ");
            let head = paragraphs(&format!(
                "---------- Forwarded message ----------\nFrom: {}\nDate: {when}\nSubject: {}\nTo: {to}",
                display(&summary.from),
                summary.subject,
            ));
            content.html += &format!("<p></p>{head}<p></p>{quote}");
        }
    }
}
