use crate::{Address, CryptoStatus, Flags, ListInfo, MailboxRole};

/// A mailbox as its server describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteMailbox {
    /// What the server calls it: an IMAP name or a JMAP id.
    pub remote_id: String,
    /// For display, with `/` between levels.
    pub path: String,
    pub role: Option<MailboxRole>,
}

/// What a message's headers and its server say about it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Envelope {
    /// Identifies the message within its mailbox.
    pub remote_uid: String,
    /// Identifies it across mailboxes, where the server supports that.
    pub provider_id: Option<String>,
    pub message_id: Option<String>,
    /// From References and In-Reply-To.
    pub references: Vec<String>,
    pub subject: String,
    pub from: Address,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub bcc: Vec<Address>,
    pub reply_to: Vec<Address>,
    pub received_at: i64,
    pub size: u64,
    pub flags: Flags,
    /// A guess until the body has been read.
    pub has_attachments: bool,
    pub list: ListInfo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedAttachment {
    /// Index of the MIME part in the message.
    pub part: u32,
    pub name: String,
    pub mime: String,
    pub size: u64,
    pub content_id: Option<String>,
    pub inline: bool,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParsedBody {
    pub text: String,
    /// Sanitised HTML.
    pub html: Option<String>,
    pub preview: String,
    pub has_remote_content: bool,
    pub attachments: Vec<ParsedAttachment>,
    pub crypto: Option<CryptoStatus>,
}
