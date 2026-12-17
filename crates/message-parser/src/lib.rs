//! # velora-message-parser
//!
//! **Responsibility:** reading received messages and making their HTML safe to show.

mod css;
mod html;

use mail_parser::{
    AddressList, Message, MessageParser, TextList, decoders::html::html_to_text as to_text,
};
use velora_domain::{
    Address, CryptoKind, CryptoStatus, Envelope, ListInfo, ParsedAttachment, ParsedBody, now_ms,
};

pub use html::{is_dark, sanitize, sanitize_outgoing};

const PREVIEW_CHARS: usize = 160;

/// Plain text from HTML.
pub fn html_to_text(html: &str) -> String {
    to_text(html)
}

/// Reads the headers. What only the server knows is left empty.
pub fn parse_headers(raw: &[u8]) -> Envelope {
    let Some(message) = MessageParser::new().parse_headers(raw) else { return Envelope::default() };
    let from = addresses(message.from().or_else(|| message.sender()));
    let mut references: Vec<String> = ids(message.references());
    for id in ids(message.in_reply_to()) {
        if !references.contains(&id) {
            references.push(id);
        }
    }
    Envelope {
        message_id: message.message_id().map(str::to_owned),
        references,
        subject: single_line(message.subject().unwrap_or_default()),
        from: from.into_iter().next().unwrap_or_default(),
        to: addresses(message.to()),
        cc: addresses(message.cc()),
        bcc: addresses(message.bcc()),
        reply_to: addresses(message.reply_to()),
        // A date in the future would keep a message on top of the list for ever.
        received_at: message
            .date()
            .map_or_else(now_ms, |d| (d.to_timestamp() * 1000).min(now_ms())),
        size: raw.len() as u64,
        has_attachments: message.is_content_type("multipart", "mixed"),
        list: ListInfo::read(|name| header(raw, name).map(decoded)),
        ..Envelope::default()
    }
}

/// Some senders encode even addresses, which is meant for text in other languages only.
fn decoded(value: String) -> String {
    if !value.contains("=?") {
        return value;
    }
    let line = format!("Subject: {}\r\n\r\n", value.trim());
    let parsed = MessageParser::new().parse_headers(line.as_bytes());
    parsed.and_then(|message| message.subject().map(str::to_owned)).unwrap_or(value)
}

/// The value of the first header with this name, with its line breaks.
fn header(raw: &[u8], name: &str) -> Option<String> {
    let mut lines = raw.split_inclusive(|byte| *byte == b'\n');
    let mut value: Option<Vec<u8>> = None;
    for line in lines.by_ref().take_while(|line| !matches!(**line, [b'\r', b'\n'] | [b'\n'])) {
        let folded = matches!(line.first(), Some(b' ' | b'\t'));
        match &mut value {
            Some(value) if folded => value.extend_from_slice(line),
            Some(_) => break,
            None => {
                let start =
                    line.get(..name.len()).is_some_and(|l| l.eq_ignore_ascii_case(name.as_bytes()));
                if start && line.get(name.len()) == Some(&b':') {
                    value = Some(line[name.len() + 1..].to_vec());
                }
            }
        }
    }
    value.map(|value| String::from_utf8_lossy(&value).into_owned())
}

fn ids(list: Option<TextList<'_>>) -> Vec<String> {
    list.map(|list| list.iter().map(str::to_owned).collect()).unwrap_or_default()
}

fn addresses(list: Option<AddressList<'_>>) -> Vec<Address> {
    let Some(list) = list else { return Vec::new() };
    list.mailboxes()
        .filter_map(|mailbox| {
            let email = mailbox.address()?.trim();
            Some(Address::new(single_line(mailbox.name().unwrap_or_default()), email))
        })
        .collect()
}

/// Removes control characters and the invisible ones that reorder text.
fn single_line(text: &str) -> String {
    let visible: String = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .filter(|c| !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
        .collect();
    visible.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Reads the content of a message. Unreadable input gives an empty body, never an error.
pub fn parse_body(raw: &[u8]) -> ParsedBody {
    let Some(message) = MessageParser::new().parse(raw) else { return ParsedBody::default() };
    let html: String = message
        .html_body()
        .filter(|part| part.is_content_type("text", "html"))
        .filter_map(|part| part.text().map(|text| text.into_owned()))
        .collect();
    let text = message.text_bodies().collect::<Vec<_>>().join("\n").replace("\r\n", "\n");
    let preview =
        preview(if text.trim().is_empty() { to_text(&html) } else { text.clone() }.as_str());

    let attachments = message
        .attachments()
        .enumerate()
        .map(|(index, part)| {
            let mime = part.content_type().map_or_else(
                || "application/octet-stream".to_owned(),
                |t| {
                    format!("{}/{}", t.ctype(), t.subtype().unwrap_or("octet-stream"))
                        .to_lowercase()
                },
            );
            let nested = part.nested();
            // A path in a file name is a mistake or an attack.
            let last =
                |name: &str| name.rsplit(['/', '\\']).next().unwrap_or_default().trim().to_owned();
            let name = part.attachment_name().map(single_line);
            let name = name.map(|name| last(&name)).filter(|name| !name.is_empty());
            let name = name.unwrap_or_else(|| match &nested {
                Some(nested) => {
                    let subject = nested.headers().subject().map(single_line);
                    format!("{}.eml", subject.filter(|s| !s.is_empty()).unwrap_or("Message".into()))
                }
                None => format!("Attachment {}", index + 1),
            });
            let content_id = part.content_id().map(|id| id.trim_matches(['<', '>']).to_owned());
            let shown = content_id.as_ref().is_some_and(|id| {
                html.contains(&format!("cid:{id}")) || html.contains(&format!("cid:{}", escape(id)))
            });
            ParsedAttachment {
                part: part.id(),
                name,
                mime,
                size: part.decoded_len() as u64,
                content_id,
                inline: shown,
            }
        })
        .collect();

    let safe = (!html.trim().is_empty()).then(|| sanitize(&html));
    ParsedBody {
        crypto: crypto(&message, &text),
        has_remote_content: safe.as_deref().is_some_and(html::has_remote_content),
        html: safe,
        text,
        preview,
        attachments,
    }
}

/// `@` is sometimes escaped in `cid:` links.
fn escape(id: &str) -> String {
    id.replace('@', "%40")
}

fn preview(text: &str) -> String {
    let words = text
        .lines()
        .filter(|line| !line.trim_start().starts_with('>'))
        .flat_map(str::split_whitespace);
    let mut preview = String::new();
    for word in words {
        // Skip rulers, long links and the invisible padding used by newsletters.
        let visible = word.chars().any(char::is_alphanumeric);
        if !visible || word.starts_with("http") {
            continue;
        }
        if !preview.is_empty() {
            preview.push(' ');
        }
        preview.extend(
            word.chars().filter(|c| {
                !matches!(c, '\u{200b}'..='\u{200f}' | '\u{feff}' | '\u{34f}' | '\u{ad}')
            }),
        );
        if preview.chars().count() >= PREVIEW_CHARS {
            break;
        }
    }
    preview.chars().take(PREVIEW_CHARS).collect()
}

/// The content of one part, decoded.
pub fn part(raw: &[u8], id: u32) -> Option<Vec<u8>> {
    MessageParser::new().parse(raw)?.part(id).map(|part| part.decoded().into_owned())
}

/// The parts of an OpenPGP message that have to be opened or checked.
#[derive(Debug, PartialEq, Eq)]
pub enum Protected {
    /// `inline` if the encrypted part is plain text inside a normal message.
    Encrypted { data: Vec<u8>, inline: bool },
    /// The content exactly as it was signed, and the detached signature.
    Signed { content: Vec<u8>, signature: Vec<u8> },
}

/// Takes an OpenPGP message apart. `None` if it is not one, or is damaged.
pub fn protected(raw: &[u8]) -> Option<Protected> {
    const END: &str = "-----END PGP MESSAGE-----";
    let message = MessageParser::new().parse(raw)?;
    let root = message.content_type();
    let (kind, subtype) = root.map_or_else(Default::default, |t| {
        (t.ctype().to_lowercase(), t.subtype().unwrap_or_default().to_lowercase())
    });
    let count = u32::try_from(message.parts().count()).ok()?;
    let is = |part: u32, subtype: &str| {
        message.part(part).is_some_and(|p| p.is_content_type("application", subtype))
    };
    match (kind.as_str(), subtype.as_str()) {
        ("multipart", "encrypted") => {
            let data = (1..count).find(|&part| is(part, "octet-stream"))?;
            let data = message.part(data)?.decoded().into_owned();
            Some(Protected::Encrypted { data, inline: false })
        }
        ("multipart", "signed") => {
            let signature = (2..count).rev().find(|&part| is(part, "pgp-signature"))?;
            Some(Protected::Signed {
                content: message.part(1)?.raw().to_vec(),
                signature: message.part(signature)?.decoded().into_owned(),
            })
        }
        _ => {
            let text = message.text_bodies().next()?;
            let start = text.find("-----BEGIN PGP MESSAGE-----")?;
            let end = text[start..].find(END)? + start + END.len();
            Some(Protected::Encrypted { data: text.as_bytes()[start..end].to_vec(), inline: true })
        }
    }
}

/// Recognises encrypted and signed messages. Checking them needs keys and happens elsewhere.
fn crypto(message: &Message<'_>, text: &str) -> Option<CryptoStatus> {
    let content_type = message.content_type()?;
    let protocol = content_type.attribute("protocol").unwrap_or_default().to_lowercase();
    let subtype = content_type.subtype().unwrap_or_default().to_lowercase();
    let (kind, encrypted) = match (content_type.ctype().to_lowercase().as_str(), subtype.as_str()) {
        ("multipart", "encrypted") => (CryptoKind::OpenPgp, true),
        ("multipart", "signed") if protocol.contains("pgp") => (CryptoKind::OpenPgp, false),
        ("multipart", "signed") if protocol.contains("pkcs7") => (CryptoKind::Smime, false),
        ("application", "pkcs7-mime" | "x-pkcs7-mime") => {
            let kind = content_type.attribute("smime-type").unwrap_or("enveloped-data");
            (CryptoKind::Smime, !kind.eq_ignore_ascii_case("signed-data"))
        }
        _ if text.trim_start().starts_with("-----BEGIN PGP MESSAGE-----") => {
            (CryptoKind::OpenPgp, true)
        }
        _ => return None,
    };
    Some(CryptoStatus { kind, encrypted, decryption_error: None, signature: None })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_the_headers_say_about_bulk_mail() {
        let raw = b"From: a@x.example\r\nlist-unsubscribe: <mailto:off@x.example>,\r\n <https://x.example/off>\r\n\
            List-Id: Paper <paper.x.example>\r\nAuto-Submitted: auto-generated\r\n\r\nPrecedence: bulk\r\n";
        let list = parse_headers(raw).list;
        assert_eq!(list.unsubscribe, ["mailto:off@x.example", "https://x.example/off"]);
        assert_eq!(list.list_id.as_deref(), Some("Paper <paper.x.example>"));
        assert!(list.automatic && !list.bulk, "the body is not a header");

        let encoded = b"List-Unsubscribe: =?us-ascii?Q?=3Chttps=3A=2F=2Fx=2Eexample=2F?=\r\n =?us-ascii?Q?off=3E?=\r\n\r\n";
        assert_eq!(parse_headers(encoded).list.unsubscribe, ["https://x.example/off"]);
    }

    const MIXED: &str = concat!(
        "From: \"Ann\r\n Lee\" <ann@example.com>\r\n",
        "To: me@example.com, =?UTF-8?Q?J=C3=B6rg?= <j@example.com>\r\n",
        "Subject: =?UTF-8?B?UmU6IExhbXBlIOKYug==?=\r\n",
        "Message-ID: <2@example.com>\r\n",
        "In-Reply-To: <1@example.com>\r\n",
        "References: <0@example.com> <1@example.com>\r\n",
        "Date: Sun, 1 Mar 2026 10:00:00 +0100\r\n",
        "Content-Type: multipart/mixed; boundary=m\r\n\r\n",
        "--m\r\nContent-Type: multipart/related; boundary=r\r\n\r\n",
        "--r\r\nContent-Type: text/html; charset=iso-8859-1\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n",
        "<p>Caf=E9 <img src=3D\"cid:logo@x\"><img src=3D\"https://t.example/p.gif\"><script>x()</script></p>\r\n",
        "--r\r\nContent-Type: image/png\r\nContent-ID: <logo@x>\r\nContent-Transfer-Encoding: base64\r\n\r\niVBORw==\r\n",
        "--r--\r\n",
        "--m\r\nContent-Type: application/pdf; name=\"../a.pdf\"\r\nContent-Disposition: attachment\r\n",
        "Content-Transfer-Encoding: base64\r\n\r\nJVBERi0=\r\n",
        "--m--\r\n"
    );

    #[test]
    fn reads_headers() {
        let envelope = parse_headers(MIXED.as_bytes());
        assert_eq!(envelope.from, Address::new("Ann Lee", "ann@example.com"));
        assert_eq!(envelope.to[1], Address::new("Jörg", "j@example.com"));
        assert_eq!(envelope.subject, "Re: Lampe ☺");
        assert_eq!(envelope.message_id.as_deref(), Some("2@example.com"));
        assert_eq!(envelope.references, ["0@example.com", "1@example.com"]);
        assert_eq!(envelope.received_at, 1_772_355_600_000);
        assert!(envelope.has_attachments);
        assert_eq!(parse_headers(b"").subject, "");
    }

    #[test]
    fn reads_bodies_and_attachments() {
        let body = parse_body(MIXED.as_bytes());
        assert!(body.html.as_ref().unwrap().contains("Café"));
        assert!(!body.html.as_ref().unwrap().contains("script"));
        assert!(body.has_remote_content);
        assert_eq!(body.preview, "Café");
        let [image, pdf] = &body.attachments[..] else { panic!("{:?}", body.attachments) };
        assert!(image.inline && !pdf.inline);
        assert_eq!(
            (pdf.name.as_str(), pdf.mime.as_str(), pdf.size),
            ("a.pdf", "application/pdf", 5)
        );
        assert_eq!(part(MIXED.as_bytes(), pdf.part).unwrap(), b"%PDF-");
        assert_eq!(parse_body(b"\xff\xfe garbage").attachments, []);
    }

    #[test]
    fn takes_openpgp_messages_apart() {
        let signed = "Content-Type: multipart/signed; protocol=\"application/pgp-signature\"; boundary=b\r\n\r\n\
             --b\r\nContent-Type: multipart/mixed; boundary=c\r\n\r\n--c\r\n\r\nx \r\n--c--\r\n\r\n--b\r\n\
             Content-Type: application/pgp-signature\r\n\r\nSIG\r\n--b--\r\n";
        let Some(Protected::Signed { content, signature }) = protected(signed.as_bytes()) else {
            panic!()
        };
        assert_eq!(
            String::from_utf8(content).unwrap(),
            "Content-Type: multipart/mixed; boundary=c\r\n\r\n--c\r\n\r\nx \r\n--c--\r\n"
        );
        assert_eq!(signature.trim_ascii(), b"SIG");
        let inline = "Content-Type: text/plain\r\n\r\nHi\r\n-----BEGIN PGP MESSAGE-----\r\n\r\nabc\r\n\
             -----END PGP MESSAGE-----\r\nbye";
        let Some(Protected::Encrypted { data, inline: true }) = protected(inline.as_bytes()) else {
            panic!()
        };
        assert!(data.starts_with(b"-----BEGIN") && data.ends_with(b"MESSAGE-----"));
        assert_eq!(protected(MIXED.as_bytes()), None);
    }

    #[test]
    fn recognises_protected_messages() {
        let kind = |head: &str| {
            parse_body(format!("{head}\r\n\r\n--b\r\n\r\nx\r\n--b--\r\n").as_bytes())
                .crypto
                .map(|c| (c.kind, c.encrypted))
        };
        assert_eq!(
            kind(
                "Content-Type: multipart/encrypted; protocol=\"application/pgp-encrypted\"; boundary=b"
            ),
            Some((CryptoKind::OpenPgp, true))
        );
        assert_eq!(
            kind(
                "Content-Type: multipart/signed; protocol=\"application/pkcs7-signature\"; boundary=b"
            ),
            Some((CryptoKind::Smime, false))
        );
        assert_eq!(kind("Content-Type: multipart/mixed; boundary=b"), None);
    }
}
