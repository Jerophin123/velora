//! # velora-mime-engine
//!
//! **Responsibility:** building outgoing messages.
//!
//! A message is built in two steps, because signing and encrypting work on the finished content:
//! [`entity`] makes the content, and [`message`] puts the headers in front of it.

use mail_builder::{
    headers::{
        Header, address, content_type::ContentType, date::Date, message_id::MessageId, text::Text,
    },
    mime::{BodyPart, MimePart, make_boundary},
};
use velora_domain::Address;

/// Everything above the content. There is no field for blind copies: those only go into the
/// envelope, never into the message.
#[derive(Debug, Clone, Default)]
pub struct Headers {
    pub from: Address,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub subject: String,
    pub message_id: String,
    pub date_ms: i64,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct File {
    pub name: String,
    pub mime: String,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct Content {
    pub text: String,
    /// Sent along with the plain text.
    pub html: Option<String>,
    pub files: Vec<File>,
}

/// A new Message-ID. It uses the sender's domain and says nothing about this computer.
pub fn new_message_id(from: &str) -> String {
    let domain = from.rsplit_once('@').map_or("localhost", |(_, domain)| domain);
    let domain = if domain.is_ascii() { domain } else { "localhost" };
    format!("{}@{domain}", uuid::Uuid::new_v4())
}

fn write(part: MimePart<'_>) -> Vec<u8> {
    let mut out = Vec::new();
    part.write_part(&mut out);
    out
}

/// The content with its own content headers.
pub fn entity(content: Content) -> Vec<u8> {
    let text = MimePart::new("text/plain", BodyPart::Text(content.text.into()));
    let body = match content.html {
        None => text,
        Some(html) => {
            let html = MimePart::new("text/html", BodyPart::Text(html.into()));
            MimePart::new("multipart/alternative", vec![text, html])
        }
    };
    if content.files.is_empty() {
        return write(body);
    }
    let mut parts = vec![body];
    for file in content.files {
        // A text type would have its line endings changed, and the type comes from the file's name.
        let mime = if file.mime.starts_with("text/") || !valid_type(&file.mime) {
            "application/octet-stream".to_owned()
        } else {
            file.mime
        };
        parts.push(MimePart::new(mime, BodyPart::Binary(file.data.into())).attachment(file.name));
    }
    write(MimePart::new("multipart/mixed", parts))
}

fn valid_type(mime: &str) -> bool {
    let token = |text: &str| {
        !text.is_empty()
            && text.bytes().all(|b| b.is_ascii_alphanumeric() || b"!#$&-^_.+".contains(&b))
    };
    mime.split_once('/').is_some_and(|(a, b)| token(a) && token(b))
}

/// Puts the headers in front of finished content.
pub fn message(headers: &Headers, entity: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(entity.len() + 1024);
    let mut add = |name: &str, value: &dyn Fn(&mut Vec<u8>, usize)| {
        out.extend_from_slice(name.as_bytes());
        out.extend_from_slice(b": ");
        value(&mut out, name.len() + 2);
        if !out.ends_with(b"\r\n") {
            out.extend_from_slice(b"\r\n");
        }
    };
    let list = |people: &[Address]| {
        address::Address::new_list(
            people
                .iter()
                .map(|person| {
                    let name = Some(person.name.clone()).filter(|name| !name.is_empty());
                    address::Address::new_address(name, person.email.clone())
                })
                .collect(),
        )
    };
    add("Date", &|out, at| Date::new(headers.date_ms / 1000).write_header(out, at));
    add("From", &|out, at| list(std::slice::from_ref(&headers.from)).write_header(out, at));
    if !headers.to.is_empty() {
        add("To", &|out, at| list(&headers.to).write_header(out, at));
    }
    if !headers.cc.is_empty() {
        add("Cc", &|out, at| list(&headers.cc).write_header(out, at));
    }
    add("Subject", &|out, at| Text::new(headers.subject.clone()).write_header(out, at));
    add("Message-ID", &|out, at| MessageId::new(headers.message_id.clone()).write_header(out, at));
    if let Some(id) = &headers.in_reply_to {
        add("In-Reply-To", &|out, at| MessageId::new(id.clone()).write_header(out, at));
    }
    if !headers.references.is_empty() {
        add("References", &|out, at| {
            MessageId::from(&headers.references[..]).write_header(out, at)
        });
    }
    out.extend_from_slice(b"MIME-Version: 1.0\r\n");
    out.extend_from_slice(entity);
    out
}

/// RFC 3156: an OpenPGP message as the only content.
pub fn pgp_encrypted(armored: &str) -> Vec<u8> {
    let control =
        MimePart::new("application/pgp-encrypted", BodyPart::Text("Version: 1\r\n".into()));
    let content_type =
        ContentType::new("application/octet-stream").attribute("name", "encrypted.asc");
    let data = MimePart::new(content_type, BodyPart::Text(armored.to_owned().into()))
        .transfer_encoding("7bit")
        .inline();
    let outer =
        ContentType::new("multipart/encrypted").attribute("protocol", "application/pgp-encrypted");
    write(MimePart::new(outer, vec![control, data]))
}

/// RFC 3156: content and its detached signature. The content's bytes stay exactly as they were signed.
pub fn pgp_signed(content: &[u8], armored: &str, digest: &str) -> Vec<u8> {
    let content_type =
        ContentType::new("application/pgp-signature").attribute("name", "signature.asc");
    let signature = MimePart::new(content_type, BodyPart::Text(armored.to_owned().into()))
        .transfer_encoding("7bit");
    let boundary = make_boundary("_");
    let mut out = format!(
        "Content-Type: multipart/signed; micalg=\"{digest}\"; protocol=\"application/pgp-signature\";\r\n\tboundary=\"{boundary}\"\r\n\r\n--{boundary}\r\n"
    )
    .into_bytes();
    out.extend_from_slice(content);
    out.extend_from_slice(format!("\r\n--{boundary}\r\n").as_bytes());
    out.extend_from_slice(&write(signature));
    out.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    out
}

#[cfg(test)]
mod tests {
    use velora_message_parser::{parse_body, parse_headers, part};

    use super::*;

    fn headers() -> Headers {
        Headers {
            from: Address::new("Jörg \"J\" Müller", "j@example.com"),
            to: vec![Address::new("", "a@example.com"), Address::new("B, C", "b@example.com")],
            cc: vec![Address::new("日本語", "c@example.com")],
            subject: "Prüfung ".repeat(20) + "end",
            message_id: "new@example.com".into(),
            date_ms: 1_772_355_600_000,
            in_reply_to: Some("2@example.com".into()),
            references: (0..30).map(|n| format!("{n}-long-reference@example.com")).collect(),
        }
    }

    #[test]
    fn messages_survive_a_round_trip() {
        let content = Content {
            text: "Grüße\n.\nFrom here".into(),
            html: Some("<p>Grüße</p>".into()),
            files: vec![
                File {
                    name: "Rechnung März.pdf".into(),
                    mime: "application/pdf".into(),
                    data: vec![0, 13, 10, 255],
                },
                File {
                    name: "x\r\nBcc: evil@example.com.txt".into(),
                    mime: "bad\r\nX: y/z".into(),
                    data: b"a\nb".to_vec(),
                },
            ],
        };
        let raw = message(&headers(), &entity(content));
        assert!(raw.is_ascii());
        assert!(!String::from_utf8_lossy(&raw).contains("\"\" <"), "an empty name");
        assert!(
            raw.split(|b| *b == b'\n').all(|line| line.len() <= 998 && !line.starts_with(b"Bcc"))
        );
        assert!(
            !String::from_utf8_lossy(&raw).replace("\r\n", "").contains('\n'),
            "bare line feed"
        );

        let parsed = parse_headers(&raw);
        let sent = headers();
        assert_eq!((parsed.from, parsed.to, parsed.cc), (sent.from, sent.to, sent.cc));
        assert_eq!((parsed.subject, parsed.received_at), (sent.subject, sent.date_ms));
        assert_eq!(parsed.message_id, Some(sent.message_id));
        assert_eq!(parsed.references.len(), 31);
        let body = parse_body(&raw);
        assert_eq!(body.text.trim_end(), "Grüße\n.\nFrom here");
        assert_eq!(body.html.as_deref().map(str::trim), Some("<p>Grüße</p>"));
        assert_eq!(body.attachments[0].name, "Rechnung März.pdf");
        assert_eq!(part(&raw, body.attachments[0].part).unwrap(), [0, 13, 10, 255]);
        assert_eq!(part(&raw, body.attachments[1].part).unwrap(), b"a\nb");
    }

    #[test]
    fn signed_content_is_untouched() {
        let content = entity(Content { text: "Hello\n\n".into(), ..Content::default() });
        let raw = message(
            &headers(),
            &pgp_signed(&content, "-----BEGIN PGP SIGNATURE-----\r\n", "pgp-sha512"),
        );
        assert!(raw.windows(content.len()).any(|window| window == content));
        let crypto = parse_body(&raw).crypto.unwrap();
        assert_eq!((crypto.kind, crypto.encrypted), (velora_domain::CryptoKind::OpenPgp, false));
        let raw = message(&headers(), &pgp_encrypted("-----BEGIN PGP MESSAGE-----\r\n\r\nx\r\n"));
        assert!(parse_body(&raw).crypto.unwrap().encrypted);
    }
}
