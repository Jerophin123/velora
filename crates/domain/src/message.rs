use crate::{AccountId, Address, AttachmentId, Category, LabelId, MailboxId, MessageId, ThreadId};

entity! {
    #[derive(Default, Eq)]
    pub struct Flags {
        pub read: bool,
        pub starred: bool,
        pub answered: bool,
        pub forwarded: bool,
        pub draft: bool,
        /// Other server keywords, used for labels. `None` if the server does not store them.
        pub keywords: Option<Vec<String>>,
    }
}

entity! {
    /// One row of a message list.
    #[derive(Eq)]
    pub struct MessageSummary {
        pub id: MessageId,
        pub account_id: AccountId,
        pub thread_id: ThreadId,
        /// Messages in the same conversation, in any mailbox.
        pub thread_count: u32,
        pub from: Address,
        pub to: Vec<Address>,
        pub subject: String,
        pub preview: String,
        pub received_at: i64,
        pub read: bool,
        pub starred: bool,
        pub answered: bool,
        pub forwarded: bool,
        pub has_attachments: bool,
        pub snoozed_until: Option<i64>,
        pub labels: Vec<LabelId>,
        pub mailbox_ids: Vec<MailboxId>,
        /// `None` until it has been decided.
        pub category: Option<Category>,
        pub priority: bool,
        /// When a reminder about this message is due.
        pub follow_up_at: Option<i64>,
    }
}

entity! {
    #[derive(Eq)]
    pub struct Attachment {
        pub id: AttachmentId,
        pub name: String,
        pub mime: String,
        pub size: u64,
        /// Shown inside the message body rather than listed below it.
        pub inline: bool,
    }
}

stored_enum!(BodyState {
    /// Only the headers are stored.
    Missing = "missing",
    Present = "present",
});

stored_enum!(CryptoKind { OpenPgp = "openPgp", Smime = "smime" });

entity! {
    /// Result of checking a signature.
    #[derive(Eq)]
    #[serde(tag = "state", rename_all_fields = "camelCase")]
    pub enum SignatureStatus {
        /// The content is intact and the signer's key belongs to the sender's address.
        Valid { signer: String },
        /// The content is intact, but the signer is not trusted or is not the sender.
        Untrusted { signer: String, reason: String },
        /// The key needed to check the signature is missing.
        UnknownKey { key_id: String },
        /// The content or the signature was changed.
        Invalid { reason: String },
    }
}

entity! {
    #[derive(Eq)]
    pub struct CryptoStatus {
        pub kind: CryptoKind,
        pub encrypted: bool,
        /// Why an encrypted message could not be read.
        pub decryption_error: Option<String>,
        pub signature: Option<SignatureStatus>,
    }
}

entity! {
    /// A message as shown in the reader.
    #[derive(Eq)]
    pub struct MessageDetail {
        #[serde(flatten)]
        pub summary: MessageSummary,
        pub cc: Vec<Address>,
        pub bcc: Vec<Address>,
        pub reply_to: Vec<Address>,
        pub body: BodyState,
        pub text: String,
        /// The HTML itself is only served to the isolated message frame.
        pub has_html: bool,
        /// The HTML refers to images on other servers, which are blocked until allowed.
        pub has_remote_content: bool,
        pub attachments: Vec<Attachment>,
        pub crypto: Option<CryptoStatus>,
        pub size: u64,
        /// Why the message is in its category.
        pub category_reason: String,
        /// Why it is a priority. Empty if it is not.
        pub priority_reason: String,
        /// The sender names a way to unsubscribe.
        pub unsubscribes: bool,
    }
}
