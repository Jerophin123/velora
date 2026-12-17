//! What the workspace shows besides single messages: follow-ups, activity, people, newsletters and
//! attachments.

use crate::{
    AccountId, Address, AttachmentId, Category, Contact, DraftId, FollowUpId, MessageId,
    MessageSummary, RuleId, SenderPreference, ThreadId,
};

stored_enum!(FollowUpKind {
    /// Waiting for someone to answer a message the person sent.
    Reply = "reply",
    /// Reminds the person to answer a message they received.
    Respond = "respond",
});

stored_enum!(FollowUpState {
    Open = "open",
    /// The answer came.
    Answered = "answered",
    Done = "done",
    Dismissed = "dismissed",
});

entity! {
    #[derive(Eq)]
    pub struct FollowUp {
        pub id: FollowUpId,
        pub account_id: AccountId,
        pub message_id: MessageId,
        pub thread_id: ThreadId,
        pub kind: FollowUpKind,
        pub state: FollowUpState,
        pub subject: String,
        /// Who was written to, or who wrote.
        pub people: Vec<Address>,
        /// When the message was sent or received.
        pub message_at: i64,
        pub due_at: i64,
        pub note: String,
        pub created_at: i64,
        pub resolved_at: Option<i64>,
    }
}

entity! {
    /// A message that may need a follow-up. Only ever a proposal.
    #[derive(Eq)]
    pub struct FollowUpSuggestion {
        pub message: MessageSummary,
        pub kind: FollowUpKind,
        /// Shown to the person.
        pub reason: String,
    }
}

stored_enum!(ActivityKind {
    AccountConnected = "accountConnected",
    AccountRemoved = "accountRemoved",
    SignInNeeded = "signInNeeded",
    SyncFailed = "syncFailed",
    SyncRecovered = "syncRecovered",
    SyncCompleted = "syncCompleted",
    SendFailed = "sendFailed",
});

entity! {
    #[derive(Eq)]
    pub struct Activity {
        pub id: i64,
        pub at: i64,
        pub kind: ActivityKind,
        pub account_id: Option<AccountId>,
        pub detail: String,
    }
}

stored_enum!(TimelineKind {
    Received = "received",
    Sent = "sent",
    Replied = "replied",
    Scheduled = "scheduled",
    FollowUp = "followUp",
    Account = "account",
    Sync = "sync",
    Rule = "rule",
});

entity! {
    #[derive(Eq)]
    pub struct TimelineEntry {
        /// Unique and stable, for lists.
        pub key: String,
        pub at: i64,
        pub kind: TimelineKind,
        pub account_id: Option<AccountId>,
        pub title: String,
        pub detail: String,
        pub message_id: Option<MessageId>,
        pub draft_id: Option<DraftId>,
        /// Set for account and synchronisation events.
        pub activity: Option<ActivityKind>,
    }
}

entity! {
    #[derive(Eq)]
    pub struct TimelineRequest {
        pub kinds: Vec<TimelineKind>,
        pub account_id: Option<AccountId>,
        /// Part of a name or address.
        pub person: String,
        /// Inclusive start, in milliseconds.
        pub since: Option<i64>,
        /// Exclusive end. Also used to continue a list.
        pub before: Option<i64>,
        pub limit: u32,
    }
}

entity! {
    /// Everything received from one sender of bulk mail.
    #[derive(Eq)]
    pub struct Newsletter {
        pub sender: Address,
        pub category: Category,
        pub total: u32,
        pub unread: u32,
        /// Received in the last 30 days.
        pub recent: u32,
        /// Messages whose subject this sender used before.
        pub repeated: u32,
        pub in_inbox: u32,
        pub first_at: i64,
        pub last_at: i64,
        pub last_message_id: MessageId,
        pub last_subject: String,
        pub unsubscribes: bool,
    }
}

stored_enum!(AttachmentKind {
    Image = "image",
    Pdf = "pdf",
    Document = "document",
    Spreadsheet = "spreadsheet",
    Presentation = "presentation",
    Archive = "archive",
    Media = "media",
    Calendar = "calendar",
    Other = "other",
});

impl AttachmentKind {
    /// The file endings that decide the kind, and the beginning of matching media types.
    pub const fn marks(self) -> (&'static [&'static str], &'static [&'static str]) {
        match self {
            Self::Image => (
                &["png", "jpg", "jpeg", "gif", "webp", "heic", "bmp", "svg", "tif", "tiff"],
                &["image/"],
            ),
            Self::Pdf => (&["pdf"], &["application/pdf"]),
            Self::Document => {
                (&["doc", "docx", "odt", "rtf", "txt", "md", "pages"], &["text/plain"])
            }
            Self::Spreadsheet => (&["xls", "xlsx", "ods", "csv", "numbers"], &["text/csv"]),
            Self::Presentation => (&["ppt", "pptx", "odp", "key"], &[]),
            Self::Archive => {
                (&["zip", "7z", "rar", "gz", "tar", "bz2", "xz"], &["application/zip"])
            }
            Self::Media => (
                &["mp3", "wav", "m4a", "ogg", "flac", "mp4", "mov", "mkv", "webm", "avi"],
                &["audio/", "video/"],
            ),
            Self::Calendar => (&["ics"], &["text/calendar"]),
            Self::Other => (&[], &[]),
        }
    }

    pub fn of(name: &str, mime: &str) -> Self {
        let (name, mime) = (name.to_lowercase(), mime.to_lowercase());
        let ending = name.rsplit_once('.').map_or("", |(_, ending)| ending);
        let known =
            |test: &dyn Fn(Self) -> bool| Self::ALL.iter().copied().find(|kind| test(*kind));
        known(&|kind| kind.marks().0.contains(&ending))
            .or_else(|| known(&|kind| kind.marks().1.iter().any(|start| mime.starts_with(start))))
            .unwrap_or(Self::Other)
    }
}

stored_enum!(AttachmentSort { Newest = "newest", Largest = "largest", Name = "name" });

entity! {
    #[derive(Eq)]
    pub struct AttachmentRequest {
        /// Part of a file name, a subject or a sender.
        pub search: String,
        pub kind: Option<AttachmentKind>,
        pub account_id: Option<AccountId>,
        pub sender: Option<String>,
        pub thread_id: Option<ThreadId>,
        pub since: Option<i64>,
        pub before: Option<i64>,
        pub sort: AttachmentSort,
        pub offset: u32,
        pub limit: u32,
    }
}

entity! {
    #[derive(Eq)]
    pub struct AttachmentEntry {
        /// Empty while the message has only been announced by the server.
        pub id: Option<AttachmentId>,
        pub name: String,
        pub kind: AttachmentKind,
        pub size: u64,
        pub message_id: MessageId,
        pub thread_id: ThreadId,
        pub account_id: AccountId,
        pub from: Address,
        pub subject: String,
        pub received_at: i64,
    }
}

entity! {
    #[derive(Eq)]
    pub struct PersonSummary {
        pub address: Address,
        pub contact: bool,
        pub received: u32,
        pub written: u32,
        pub last_at: Option<i64>,
        pub priority: bool,
    }
}

entity! {
    /// Everything known about one address, all of it from stored mail and the contacts.
    #[derive(Eq)]
    pub struct PersonProfile {
        pub address: Address,
        pub contact: Option<Contact>,
        pub preference: Option<SenderPreference>,
        pub received: u32,
        pub sent: u32,
        pub first_at: Option<i64>,
        pub last_received_at: Option<i64>,
        pub last_sent_at: Option<i64>,
        pub account_ids: Vec<AccountId>,
        pub messages: Vec<MessageSummary>,
        pub attachments: Vec<AttachmentEntry>,
        pub follow_ups: Vec<FollowUp>,
    }
}

entity! {
    #[derive(Eq)]
    pub struct RuleRun {
        pub id: i64,
        pub rule_id: RuleId,
        pub message_id: Option<MessageId>,
        pub subject: String,
        pub from: Address,
        pub at: i64,
        pub actions: String,
        pub error: Option<String>,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attachments_are_sorted_by_name_before_type() {
        for (name, mime, kind) in [
            ("plan.PDF", "application/octet-stream", AttachmentKind::Pdf),
            ("photo", "image/jpeg", AttachmentKind::Image),
            ("report.xlsx", "application/zip", AttachmentKind::Spreadsheet),
            ("setup.exe", "application/x-msdownload", AttachmentKind::Other),
        ] {
            assert_eq!(AttachmentKind::of(name, mime), kind, "{name}");
        }
    }
}
