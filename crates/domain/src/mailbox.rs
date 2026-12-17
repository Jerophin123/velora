use crate::{AccountId, MailboxId};

stored_enum!(
    /// A mailbox's special use.
    MailboxRole {
        Inbox = "inbox", Drafts = "drafts", Sent = "sent", Archive = "archive",
        Junk = "junk", Trash = "trash",
        /// Every message in the account, as in Gmail.
        All = "all",
    }
);

entity! {
    #[derive(Eq)]
    pub struct Mailbox {
        pub id: MailboxId,
        pub account_id: AccountId,
        /// The last part of the path, for display.
        pub name: String,
        /// Full path with `/` between levels.
        pub path: String,
        pub role: Option<MailboxRole>,
        pub unread: u32,
        pub total: u32,
    }
}

/// Guesses the special use of a mailbox from its name, for servers without SPECIAL-USE.
pub fn role_from_name(path: &str) -> Option<MailboxRole> {
    let lower = path.to_lowercase();
    let name = lower.strip_prefix("inbox.").or(lower.strip_prefix("inbox/")).unwrap_or(&lower);
    Some(match name {
        "inbox" => MailboxRole::Inbox,
        "drafts" | "draft" => MailboxRole::Drafts,
        "sent" | "sent items" | "sent messages" | "sent mail" => MailboxRole::Sent,
        "archive" | "archives" => MailboxRole::Archive,
        "junk" | "spam" | "junk email" | "junk e-mail" | "bulk" | "bulk mail" => MailboxRole::Junk,
        "trash" | "deleted items" | "deleted messages" | "bin" => MailboxRole::Trash,
        _ => return None,
    })
}
