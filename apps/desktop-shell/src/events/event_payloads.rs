use serde::Serialize;
use velora_domain::{AccountId, AccountStatus, DraftId, MessageId};
use velora_settings::AppSettings;

/// Increase when a payload changes in a way an older listener would misread.
pub const EVENT_VERSION: u16 = 2;

pub const SETTINGS_UPDATED: &str = "settings:updated";
pub const CORE_EVENT: &str = "core:event";

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct SettingsUpdated {
    pub version: u16,
    pub settings: AppSettings,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CoreEvent {
    pub version: u16,
    pub event: CoreNews,
}

/// What kind of stored mail is different now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum MailChange {
    Added,
    Removed,
    Flags,
    Content,
    Sorted,
    Mailboxes,
    Other,
}

/// Something happened that the interface did not cause, or not directly. Payloads name things and
/// count them. They never carry message text, passwords or tokens.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum CoreNews {
    /// Lists and counts may look different now.
    MailChanged {
        changes: Vec<MailChange>,
    },
    NewMail {
        messages: Vec<MessageId>,
    },
    OutboxChanged,
    FollowUpsChanged,
    AccountsChanged,
    AccountStatus {
        account_id: AccountId,
        status: AccountStatus,
    },
    MessageSent {
        /// It waited for a time the person had chosen.
        scheduled: bool,
        subject: String,
    },
    SendFailed {
        draft_id: DraftId,
        subject: String,
        error: String,
    },
    /// Snoozed messages are back.
    Reminder {
        count: u32,
    },
    FollowUpsDue {
        count: u32,
        reply_to: Option<MessageId>,
    },
    /// Files were dropped on the window and wait for `draft_attach_dropped`.
    FilesDropped {
        count: u32,
    },
    /// Show this draft, for example after an email link was clicked.
    OpenDraft {
        draft_id: DraftId,
    },
    /// Show this message, after its notification was clicked. Only Windows reports clicks.
    #[cfg_attr(not(windows), allow(dead_code))]
    OpenMessage {
        message_id: MessageId,
    },
    /// Show the inbox, after a notification about several messages was clicked.
    #[cfg_attr(not(windows), allow(dead_code))]
    OpenInbox,
    /// Start a new message, from the tray.
    Compose,
}
