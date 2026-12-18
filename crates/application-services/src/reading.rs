//! Opening messages. Content of encrypted messages stays in memory and is never stored.

use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, PoisonError},
};

use velora_domain::{
    Attachment, AttachmentId, BodyState, CryptoKind, MessageDetail, MessageId, ParsedBody,
};
use velora_message_parser::Protected;
use velora_security::pgp;
use velora_settings::ReadingSize;

use crate::{ErrorKind, Result, ServiceError, Services};

const KEPT: usize = 8;
/// Marks attachments of decrypted messages, which have no row in the database.
const DECRYPTED: &str = "decrypted:";

struct Decrypted {
    body: ParsedBody,
    raw: Vec<u8>,
}

/// The decrypted messages that were opened last.
#[derive(Default)]
pub struct Opened(Mutex<VecDeque<(MessageId, Arc<Decrypted>)>>);

impl Opened {
    fn get(&self, id: &MessageId) -> Option<Arc<Decrypted>> {
        let opened = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        opened.iter().find(|(known, _)| known == id).map(|(_, message)| message.clone())
    }

    fn put(&self, id: &MessageId, message: Decrypted) -> Arc<Decrypted> {
        let message = Arc::new(message);
        let mut opened = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        opened.retain(|(known, _)| known != id);
        opened.push_front((id.clone(), message.clone()));
        opened.truncate(KEPT);
        message
    }

    /// After keys have changed.
    pub(crate) fn clear(&self) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).clear();
    }
}

dto! {
    pub struct OpenMessage {
        pub detail: MessageDetail,
        /// The person always wants to see this sender's images.
        pub show_remote: bool,
    }
}

/// A file taken out of a message.
pub struct AttachmentFile {
    /// Safe to use as a file name.
    pub name: String,
    pub mime: String,
    pub data: Vec<u8>,
}

/// The page shown in the isolated message frame, and the policy it must be served with.
pub struct MessageDocument {
    pub html: String,
    pub policy: String,
}

/// How a message is shown.
#[derive(Debug, Clone, Copy, Default)]
pub struct Reading {
    /// Loads images from other servers.
    pub images: bool,
    pub size: ReadingSize,
    /// Darkens messages that are not dark already.
    pub dark: bool,
}

const PAGE_STYLE: &str = ":root{color-scheme:light}\
body{margin:0;padding:20px 24px;font:15px/1.55 system-ui,sans-serif;color:#141a24;overflow-wrap:break-word}\
img{max-width:100%;height:auto}table{max-width:100%}\
blockquote{margin:0 0 0 4px;padding-left:14px;border-left:2px solid #d4dae4;color:#566074}\
pre{white-space:pre-wrap}";

/// A picture that was not loaded gets a quiet surface, so that its place and its description can be
/// seen. Pictures of one pixel only count who reads.
const BLOCKED_STYLE: &str = "img[src^=\"http\" i]:not([width=\"1\"],[height=\"1\"],[width=\"0\"],[height=\"0\"])\
{background:#8080801f;color:#566074;font:13px/1.4 system-ui,sans-serif;border-radius:4px}";

/// Turns light and dark around but keeps the hues. White becomes `--sheet` of the dark theme, see
/// apps/desktop/src/styles/tokens.css. Pictures are turned back.
const DARK_STYLE: &str = "html{background:#fff;filter:invert(.88) hue-rotate(180deg)}\
body{min-height:100vh;box-sizing:border-box}\
img{filter:invert(1) hue-rotate(180deg) contrast(1.1)}";

/// The filter does not reach the scroll bar of the page.
const DARK_BAR: &str = "html{scrollbar-color:#4f596a #1f2632}";

/// Surrounds sanitised HTML with a page for the message frame.
pub fn page(html: &str, reading: Reading) -> MessageDocument {
    let images = if reading.images { "'self' data: https:" } else { "'self' data:" };
    let policy = format!(
        "default-src 'none'; img-src {images}; style-src 'unsafe-inline'; base-uri 'none'; \
         form-action 'none'; upgrade-insecure-requests"
    );
    // Zoom also enlarges messages that bring sizes of their own.
    let zoom = match reading.size {
        ReadingSize::Small => "html{zoom:.9}",
        ReadingSize::Normal => "",
        ReadingSize::Large => "html{zoom:1.2}",
    };
    let blocked = if reading.images { "" } else { BLOCKED_STYLE };
    let bar = if reading.dark { DARK_BAR } else { "" };
    let dark = if reading.dark && !velora_message_parser::is_dark(html) { DARK_STYLE } else { "" };
    // The message brings its own style and body elements, see `velora_message_parser::sanitize`.
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"{policy}\">\
         <meta http-equiv=\"x-dns-prefetch-control\" content=\"off\">\
         <meta name=\"viewport\" content=\"width=device-width\">\
         <meta name=\"referrer\" content=\"no-referrer\"><base target=\"_blank\">\
         <style>{PAGE_STYLE}{blocked}{bar}{dark}{zoom}</style>{html}"
    );
    // The policy is also inside the page, in case a webview ignores headers of custom schemes.
    let policy = format!("{policy}; sandbox allow-popups allow-popups-to-escape-sandbox");
    MessageDocument { html, policy }
}

impl Services {
    /// Everything shown about a message. Its body is `missing` until it has been downloaded.
    pub async fn message_open(&self, id: &MessageId) -> Result<OpenMessage> {
        if self.db.body_outdated(id).await? {
            self.read_again(id).await?;
        }
        let mut detail = self.db.message(id).await?;
        // A sender can be forged, and a request could carry decrypted text away. So images in
        // encrypted messages are shown only when asked for, each time.
        let show_remote = !detail.crypto.as_ref().is_some_and(|crypto| crypto.encrypted)
            && self.db.sender_is_trusted(&detail.summary.from.email).await?;
        let pgp = detail.crypto.as_ref().is_some_and(|crypto| crypto.kind == CryptoKind::OpenPgp);
        if detail.body == BodyState::Present && pgp {
            self.unlock(&mut detail).await?;
        }
        Ok(OpenMessage { detail, show_remote })
    }

    /// Reads a stored message as this version does.
    async fn read_again(&self, id: &MessageId) -> Result<()> {
        let raw = match self.raw(id).await {
            Ok(raw) => raw,
            // What was read before is still there.
            Err(error) => {
                tracing::warn!(%error, "a stored message could not be read again");
                return Ok(());
            }
        };
        let work = move || velora_message_parser::parse_body(&raw);
        if let Ok(body) = tokio::task::spawn_blocking(work).await {
            self.db.body_save(id, &body).await?;
        }
        Ok(())
    }

    /// Downloads a message that is not stored yet.
    pub async fn message_fetch(&self, id: &MessageId) -> Result<()> {
        Ok(self.engine.fetch_body(id).await?)
    }

    async fn raw(&self, id: &MessageId) -> Result<Vec<u8>> {
        Ok(self.files.read(&self.files.message(id)).await?)
    }

    async fn unlock(&self, detail: &mut MessageDetail) -> Result<()> {
        let id = detail.summary.id.clone();
        if let Some(opened) = self.opened.get(&id) {
            show(detail, &opened);
            return Ok(());
        }
        let from = detail.summary.from.email.clone();
        let Some(crypto) = &mut detail.crypto else { return Ok(()) };
        let raw = self.raw(&id).await?;
        let known = self.certificates().await?;
        match velora_message_parser::protected(&raw) {
            Some(Protected::Signed { content, signature }) => {
                crypto.signature = Some(pgp::verify(&content, &signature, &known, &from));
            }
            Some(Protected::Encrypted { data, inline }) => {
                let keys = self.private_keys().await?;
                let work = move || pgp::decrypt(&data, &keys, &known, &from);
                let decrypted = tokio::task::spawn_blocking(work).await.map_err(|_| {
                    ServiceError::new(ErrorKind::Crypto, "The message could not be opened.")
                })?;
                let (content, signature) = match decrypted {
                    Ok(decrypted) => decrypted,
                    Err(error) => {
                        crypto.decryption_error = Some(ServiceError::from(error).message);
                        return Ok(());
                    }
                };
                let content = if inline {
                    [b"Content-Type: text/plain; charset=utf-8\r\n\r\n".as_slice(), &content]
                        .concat()
                } else {
                    content
                };
                let mut body = velora_message_parser::parse_body(&content);
                crypto.signature = signature;
                body.crypto = Some(crypto.clone());
                let opened = self.opened.put(&id, Decrypted { body, raw: content });
                show(detail, &opened);
            }
            None => crypto.decryption_error = Some("This message is damaged.".into()),
        }
        Ok(())
    }

    /// The page for the message frame. `None` if the message has no HTML.
    pub async fn message_document(
        &self,
        id: &MessageId,
        reading: Reading,
    ) -> Result<Option<MessageDocument>> {
        let html = match self.opened.get(id) {
            Some(opened) => opened.body.html.clone(),
            None => self.db.message_html(id).await?,
        };
        Ok(html.map(|html| page(&html, reading)))
    }

    /// An image that belongs to a message's HTML.
    pub async fn message_image(
        &self,
        id: &MessageId,
        content_id: &str,
    ) -> Result<Option<AttachmentFile>> {
        let (part, mime, raw) = if let Some(opened) = self.opened.get(id) {
            let mut attachments = opened.body.attachments.iter();
            let found = attachments.find(|a| a.content_id.as_deref() == Some(content_id));
            let Some(found) = found else { return Ok(None) };
            (found.part, found.mime.clone(), opened.raw.clone())
        } else {
            let Some((part, mime)) = self.db.inline_part(id, content_id).await? else {
                return Ok(None);
            };
            (part, mime, self.raw(id).await?)
        };
        if !mime.starts_with("image/") {
            return Ok(None);
        }
        let data = velora_message_parser::part(&raw, part);
        Ok(data.map(|data| AttachmentFile { name: content_id.to_owned(), mime, data }))
    }

    pub async fn attachment_file(&self, id: &AttachmentId) -> Result<AttachmentFile> {
        let gone = || ServiceError::from(velora_storage::StorageError::NotFound);
        let (part, name, mime, raw) = if let Some(rest) = id.as_str().strip_prefix(DECRYPTED) {
            let (message, part) = rest.split_once(':').ok_or_else(gone)?;
            let opened = self.opened.get(&message.to_owned().into()).ok_or_else(|| {
                ServiceError::new(ErrorKind::NotFound, "Please open the encrypted message again.")
            })?;
            let part: u32 = part.parse().map_err(|_| gone())?;
            let found = opened.body.attachments.iter().find(|a| a.part == part).ok_or_else(gone)?;
            (part, found.name.clone(), found.mime.clone(), opened.raw.clone())
        } else {
            let (message, part, name, mime) = self.db.attachment(id).await?;
            (part, name, mime, self.raw(&message).await?)
        };
        let data = velora_message_parser::part(&raw, part).ok_or_else(gone)?;
        Ok(AttachmentFile { name: velora_storage::safe_file_name(&name), mime, data })
    }

    /// The message exactly as it was received.
    pub async fn message_source(&self, id: &MessageId) -> Result<AttachmentFile> {
        let subject = self.db.message(id).await?.summary.subject;
        let name =
            velora_storage::safe_file_name(if subject.is_empty() { "message" } else { &subject });
        Ok(AttachmentFile {
            name: format!("{name}.eml"),
            mime: "message/rfc822".into(),
            data: self.raw(id).await?,
        })
    }

    /// The header lines of a message.
    pub async fn message_headers(&self, id: &MessageId) -> Result<String> {
        let raw = self.raw(id).await?;
        let blank = |line: &[u8]| raw.windows(line.len()).position(|window| window == line);
        let end = blank(b"\r\n\r\n").or_else(|| blank(b"\n\n")).unwrap_or(raw.len());
        let headers = &raw[..end.min(128 * 1024)];
        Ok(String::from_utf8_lossy(headers).replace("\r\n", "\n"))
    }

    pub async fn sender_trust(&self, email: &str, trusted: bool) -> Result<()> {
        Ok(self.db.sender_trust(email, trusted).await?)
    }

    pub async fn senders_trusted(&self) -> Result<Vec<String>> {
        Ok(self.db.senders_trusted().await?)
    }
}

fn show(detail: &mut MessageDetail, opened: &Decrypted) {
    let body = &opened.body;
    detail.text.clone_from(&body.text);
    detail.has_html = body.html.is_some();
    detail.has_remote_content = body.has_remote_content;
    detail.crypto.clone_from(&body.crypto);
    detail.attachments = body
        .attachments
        .iter()
        .map(|attachment| Attachment {
            id: AttachmentId(format!("{DECRYPTED}{}:{}", detail.summary.id, attachment.part)),
            name: attachment.name.clone(),
            mime: attachment.mime.clone(),
            size: attachment.size,
            inline: attachment.inline,
        })
        .collect();
}
