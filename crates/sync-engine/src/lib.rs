//! # velora-sync-engine
//!
//! **Responsibility:** keeping the local store and mail servers in step: one independent worker
//! per account, the outbox, snoozed messages and rules.

mod connect;
mod engine;
mod operations;
mod outbox;
mod pass;
mod pop3;
mod rules;
mod sorting;

use velora_domain::{AccountId, AccountStatus, DraftId, FollowUpId, MessageId};
use velora_protocol_core::MailError;
use velora_storage::StorageError;

pub use connect::{ConnectionReport, check};
pub use engine::{AccountHealth, Engine};
pub use rules::subject_of;

#[derive(Debug, thiserror::Error)]
pub enum SyncError {
    #[error(transparent)]
    Mail(#[from] MailError),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

pub type Result<T, E = SyncError> = std::result::Result<T, E>;

/// How stored mail changed. Says which parts of the interface need a fresh look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MailChange {
    /// Messages were added.
    Added,
    /// Messages left a mailbox: moved or deleted.
    Removed,
    /// Read marks, stars or labels.
    Flags,
    /// The text or attachments of a message were downloaded.
    Content,
    /// Categories or priorities.
    Sorted,
    /// The list of mailboxes.
    Mailboxes,
    /// Anything else, or several of these.
    Other,
}

/// What the rest of the application hears about. Events name messages by their local identifier and
/// never carry their content, passwords or tokens.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// Stored mail changed in some way that lists and counts show.
    MailChanged(MailChange),
    Status {
        account: AccountId,
        status: AccountStatus,
    },
    /// Unread messages that arrived in an inbox, after rules have run.
    NewMail {
        messages: Vec<MessageId>,
    },
    /// Snoozed messages returned.
    Reminder {
        messages: Vec<MessageId>,
    },
    /// Follow-ups were added, answered or changed.
    FollowUpsChanged,
    /// Follow-ups that are due now.
    FollowUpsDue {
        follow_ups: Vec<FollowUpId>,
    },
    /// Accounts were added, removed or changed.
    AccountsChanged,
    /// A message changed its state in the outbox.
    OutboxChanged,
    MessageSent {
        /// The message waited for a time the person had chosen.
        scheduled: bool,
        subject: String,
    },
    SendFailed {
        draft: DraftId,
        subject: String,
        error: String,
    },
}
