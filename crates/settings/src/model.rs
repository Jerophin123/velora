use std::{collections::BTreeMap, ops::RangeInclusive};

use serde::{Deserialize, Serialize};

use crate::SettingsEntry;

/// Allowed width of the message list, in logical pixels.
pub const MESSAGE_LIST_WIDTH: RangeInclusive<u16> = 280..=640;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "ts"), derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(any(test, feature = "ts"), derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum Density {
    #[default]
    Comfortable,
    Compact,
}

/// A choice between names, stored as text.
macro_rules! choice {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[cfg_attr(any(test, feature = "ts"), derive(ts_rs::TS), ts(export))]
        #[serde(rename_all = "camelCase")]
        pub enum $name { $($(#[$vmeta])* $variant),+ }
    };
}

choice!(
    /// How far the first-run setup has come. Stored, so that it continues after a restart.
    SetupStep {
        #[default]
        Welcome,
        Account,
        Verify,
        Identity,
        Appearance,
        Workspace,
        Complete,
        Done,
    }
);
choice!(StartScreen {
    #[default]
    CommandCentre,
    Inbox
});
choice!(
    /// Where an opened message appears.
    ReadingPane {
        #[default]
        Right,
        Bottom
    }
);
choice!(ReadingSize {
    Small,
    #[default]
    Normal,
    Large
});
choice!(
    /// Which new mail is announced by the operating system.
    MailNotifications {
        #[default]
        All,
        Priority,
        None
    }
);
choice!(
    /// A button on the notification about a message.
    NotifyAction {
        #[default]
        Star,
        Delete,
        Archive,
        MarkRead
    }
);
choice!(
    /// A part of the Command Centre.
    HomeSection {
        #[default]
        Priority,
        NeedsReply,
        FollowUps,
        Recent,
        Scheduled,
        Snoozed,
        Drafts,
        Accounts,
        Activity,
        Traffic,
        Categories,
        Senders,
    }
);
choice!(
    /// Where the optional assistant runs.
    AssistantMode {
        #[default]
        Off,
        Local,
        External
    }
);
choice!(
    /// The protocol an external assistant speaks.
    AssistantService {
        #[default]
        OpenAi,
        Anthropic,
        /// Both of these speak the protocol of OpenAI.
        OpenRouter,
        HuggingFace
    }
);

/// The longest time a sent message can be held back.
pub const UNDO_SEND_SECONDS: RangeInclusive<u8> = 0..=30;
const NOTIFY_ACTIONS: usize = 2;
const MINUTES_PER_DAY: u16 = 24 * 60;

/// Declares the settings once, and from them the stored form, the patch and how it is applied.
macro_rules! settings {
    ($($(#[$meta:meta])* $name:ident: $type:ty = $default:expr,)+) => {
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[cfg_attr(any(test, feature = "ts"), derive(ts_rs::TS), ts(export))]
        #[serde(rename_all = "camelCase")]
        pub struct AppSettings { $($(#[$meta])* pub $name: $type),+ }

        impl Default for AppSettings {
            fn default() -> Self {
                Self { $($name: $default),+ }
            }
        }

        /// A partial update. Absent fields keep their current value.
        #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[cfg_attr(any(test, feature = "ts"), derive(ts_rs::TS), ts(export, optional_fields))]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        pub struct SettingsPatch {
            $(#[serde(skip_serializing_if = "Option::is_none")] pub $name: Option<$type>),+
        }

        impl AppSettings {
            pub fn apply(&mut self, patch: SettingsPatch) {
                $(if let Some(value) = patch.$name { self.$name = value; })+
            }
        }
    };
}

settings! {
    setup_step: SetupStep = SetupStep::Welcome,
    theme: ThemePreference = ThemePreference::System,
    density: Density = Density::Comfortable,
    sidebar_collapsed: bool = false,
    reading_pane_visible: bool = true,
    reading_pane: ReadingPane = ReadingPane::Right,
    reading_size: ReadingSize = ReadingSize::Normal,
    message_list_width: u16 = 384,
    /// Turns motion off even when the operating system does not ask for it.
    reduce_motion: bool = false,
    /// What opens when VELORA starts.
    start_screen: StartScreen = StartScreen::CommandCentre,
    /// The parts of the Command Centre, in order. Missing ones are hidden.
    home_sections: Vec<HomeSection> = vec![
        HomeSection::Traffic,
        HomeSection::Categories,
        HomeSection::Priority,
        HomeSection::NeedsReply,
        HomeSection::FollowUps,
        HomeSection::Recent,
        HomeSection::Senders,
        HomeSection::Scheduled,
        HomeSection::Snoozed,
        HomeSection::Drafts,
        HomeSection::Accounts,
    ],
    /// Places the person took out of the sidebar, by name.
    sidebar_hidden: Vec<String> = Vec::new(),
    /// Groups of the sidebar that are folded, by name.
    sidebar_folded: Vec<String> = vec!["more".into()],
    /// Mailboxes kept at hand, by id.
    pinned_mailboxes: Vec<String> = Vec::new(),
    /// Keys chosen by the person, by the name of the action.
    shortcuts: BTreeMap<String, String> = BTreeMap::new(),
    /// Shows the kinds of mail above the inbox.
    smart_inbox: bool = true,
    /// Signals that can make a message a priority.
    priority_contacts: bool = true,
    priority_conversations: bool = true,
    priority_marked: bool = true,
    follow_up_suggestions: bool = true,
    /// Tells the operating system about anything at all.
    notifications: bool = true,
    notify_mail: MailNotifications = MailNotifications::All,
    /// Also while VELORA is the window in front.
    notify_in_front: bool = true,
    /// Plays the mail sound of the system with the notification.
    notify_sound: bool = true,
    /// Two at most, besides answering and dismissing.
    notify_actions: Vec<NotifyAction> = vec![NotifyAction::Star, NotifyAction::Delete],
    notify_follow_ups: bool = true,
    /// When a message that was scheduled has been sent.
    notify_sent: bool = true,
    /// Accounts whose new mail is not announced, by id.
    muted_accounts: Vec<String> = Vec::new(),
    quiet_hours: bool = false,
    /// Minutes after midnight, in local time. May reach past midnight.
    quiet_from: u16 = 22 * 60,
    quiet_until: u16 = 7 * 60,
    /// Focus Mode is on until this moment.
    focus_until: i64 = 0,
    /// Closing the window leaves VELORA running, so that mail keeps arriving.
    keep_running: bool = false,
    /// Asks once a day whether there is a newer version. Never installs one.
    look_for_updates: bool = true,
    /// How long a message waits before it is really sent.
    undo_send_seconds: u8 = 8,
    assistant: AssistantMode = AssistantMode::Off,
    assistant_service: AssistantService = AssistantService::OpenAi,
    /// The address of the assistant. Its key is in the system's credential store.
    assistant_url: String = String::new(),
    assistant_model: String = String::new(),
    /// The external address the person agreed to send message text to. Another address needs a new
    /// agreement.
    assistant_consent: String = String::new(),
    /// The same for the chat, which can look through more than the message on screen.
    assistant_chat_consent: String = String::new(),
    /// The version whose news the person has seen. Empty before the first.
    seen_version: String = String::new(),
    /// The tour of VELORA waits for its first showing after the setup.
    tour_pending: bool = false,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsValidationError {
    #[error(
        "message list width must be between {min} and {max} pixels, got {0}",
        min = MESSAGE_LIST_WIDTH.start(),
        max = MESSAGE_LIST_WIDTH.end()
    )]
    MessageListWidth(u16),
    #[error("sent messages can be held back for up to {max} seconds, got {0}", max = UNDO_SEND_SECONDS.end())]
    UndoSend(u8),
    #[error("quiet hours must be a time of day")]
    QuietHours,
    #[error("a notification has room for {NOTIFY_ACTIONS} buttons")]
    NotifyActions,
    #[error("a setting is too long")]
    TooLong,
}

impl SettingsPatch {
    pub fn validate(&self) -> Result<(), SettingsValidationError> {
        if let Some(width) = self.message_list_width.filter(|w| !MESSAGE_LIST_WIDTH.contains(w)) {
            return Err(SettingsValidationError::MessageListWidth(width));
        }
        if let Some(seconds) = self.undo_send_seconds.filter(|s| !UNDO_SEND_SECONDS.contains(s)) {
            return Err(SettingsValidationError::UndoSend(seconds));
        }
        if [self.quiet_from, self.quiet_until].iter().flatten().any(|at| *at >= MINUTES_PER_DAY) {
            return Err(SettingsValidationError::QuietHours);
        }
        if self.notify_actions.as_ref().is_some_and(|actions| actions.len() > NOTIFY_ACTIONS) {
            return Err(SettingsValidationError::NotifyActions);
        }
        let lists = [
            &self.sidebar_hidden,
            &self.sidebar_folded,
            &self.pinned_mailboxes,
            &self.muted_accounts,
        ];
        let texts = [
            &self.assistant_url,
            &self.assistant_model,
            &self.assistant_consent,
            &self.assistant_chat_consent,
            &self.seen_version,
        ];
        let long = lists.into_iter().flatten().any(|list| list.len() > 500)
            || texts.into_iter().flatten().any(|text| text.len() > 500)
            || self.shortcuts.as_ref().is_some_and(|keys| keys.len() > 200)
            || self.home_sections.as_ref().is_some_and(|sections| sections.len() > 20);
        if long { Err(SettingsValidationError::TooLong) } else { Ok(()) }
    }

    /// The fields present in this patch, keyed the way they are stored.
    pub fn to_entries(&self) -> Result<Vec<SettingsEntry>, serde_json::Error> {
        match serde_json::to_value(self)? {
            serde_json::Value::Object(fields) => Ok(fields.into_iter().collect()),
            _ => Ok(Vec::new()),
        }
    }
}

/// Something worth telling the person about while they do something else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice<'a> {
    NewMail {
        account: &'a str,
        priority: bool,
    },
    FollowUp,
    SnoozeEnded,
    ScheduledSent,
    /// A message was not sent, or an account needs a new sign-in. The person would lose something
    /// by not knowing.
    Trouble,
}

impl AppSettings {
    pub fn is_focused(&self, now_ms: i64) -> bool {
        now_ms < self.focus_until
    }

    fn is_quiet(&self, minute: u16) -> bool {
        let (from, until) = (self.quiet_from, self.quiet_until);
        self.quiet_hours
            && if from <= until {
                (from..until).contains(&minute)
            } else {
                minute >= from || minute < until
            }
    }

    /// Whether the operating system should show something. Trouble is only silenced by switching
    /// notifications off altogether, never by Focus Mode or quiet hours.
    pub fn announces(&self, notice: Notice<'_>, now_ms: i64, local_minute: u16) -> bool {
        if !self.notifications {
            return false;
        }
        if notice == Notice::Trouble {
            return true;
        }
        if self.is_quiet(local_minute) {
            return false;
        }
        let focused = self.is_focused(now_ms);
        match notice {
            Notice::NewMail { account, priority } => {
                let wanted = match self.notify_mail {
                    MailNotifications::All => true,
                    MailNotifications::Priority => priority,
                    MailNotifications::None => false,
                };
                wanted
                    && (priority || !focused)
                    && !self.muted_accounts.iter().any(|a| a == account)
            }
            // The person asked to be reminded at this very moment.
            Notice::FollowUp => self.notify_follow_ups,
            Notice::SnoozeEnded => true,
            Notice::ScheduledSent => self.notify_sent && !focused,
            Notice::Trouble => true,
        }
    }

    /// Rebuilds settings from storage. An entry that is unknown or invalid keeps its default and
    /// its key is returned, so one bad row (or a newer version's setting) cannot block startup.
    pub fn from_entries(entries: Vec<SettingsEntry>) -> (Self, Vec<String>) {
        let mut settings = Self::default();
        let mut ignored = Vec::new();
        for (key, value) in entries {
            let single = serde_json::Map::from_iter([(key.clone(), value)]);
            match serde_json::from_value::<SettingsPatch>(single.into()) {
                Ok(patch) if patch.validate().is_ok() => settings.apply(patch),
                _ => ignored.push(key),
            }
        }
        (settings, ignored)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn every_setting_round_trips_through_storage_entries() {
        let patch = SettingsPatch {
            theme: Some(ThemePreference::Dark),
            density: Some(Density::Compact),
            sidebar_collapsed: Some(true),
            reading_pane_visible: Some(false),
            message_list_width: Some(500),
            reduce_motion: Some(true),
            setup_step: Some(SetupStep::Done),
            notifications: Some(false),
            keep_running: Some(true),
            look_for_updates: Some(false),
            undo_send_seconds: Some(30),
            reading_pane: Some(ReadingPane::Bottom),
            reading_size: Some(ReadingSize::Large),
            start_screen: Some(StartScreen::Inbox),
            home_sections: Some(vec![HomeSection::Activity]),
            sidebar_hidden: Some(vec!["people".into()]),
            sidebar_folded: Some(Vec::new()),
            pinned_mailboxes: Some(vec!["m1".into()]),
            shortcuts: Some([("archive".to_owned(), "x".to_owned())].into()),
            smart_inbox: Some(false),
            priority_contacts: Some(false),
            priority_conversations: Some(false),
            priority_marked: Some(false),
            follow_up_suggestions: Some(false),
            notify_mail: Some(MailNotifications::Priority),
            notify_in_front: Some(false),
            notify_sound: Some(false),
            notify_actions: Some(vec![NotifyAction::Archive]),
            notify_follow_ups: Some(false),
            notify_sent: Some(false),
            muted_accounts: Some(vec!["a1".into()]),
            quiet_hours: Some(true),
            quiet_from: Some(1),
            quiet_until: Some(2),
            focus_until: Some(3),
            assistant: Some(AssistantMode::Local),
            assistant_service: Some(AssistantService::HuggingFace),
            assistant_url: Some("http://localhost:11434".into()),
            assistant_model: Some("m".into()),
            assistant_consent: Some("x".into()),
            assistant_chat_consent: Some("x".into()),
            seen_version: Some("9.9.9".into()),
            tour_pending: Some(true),
        };
        let (restored, ignored) = AppSettings::from_entries(patch.to_entries().unwrap());
        assert!(ignored.is_empty());

        // Guards against adding a field to AppSettings but forgetting the patch or `apply`.
        let restored = serde_json::to_value(restored).unwrap();
        let defaults = serde_json::to_value(AppSettings::default()).unwrap();
        for (key, default) in defaults.as_object().unwrap() {
            assert_ne!(&restored[key], default, "{key} was not applied");
        }
    }

    #[test]
    fn bad_entries_fall_back_to_defaults_without_affecting_others() {
        let (settings, ignored) = AppSettings::from_entries(vec![
            ("theme".into(), json!("chartreuse")),
            ("messageListWidth".into(), json!(9000)),
            ("fromTheFuture".into(), json!(true)),
            ("density".into(), json!("compact")),
        ]);
        assert_eq!(ignored, ["theme", "messageListWidth", "fromTheFuture"]);
        assert_eq!(settings, AppSettings { density: Density::Compact, ..Default::default() });
    }

    #[test]
    fn notifications_respect_quiet_hours_focus_and_accounts() {
        let mail = |priority| Notice::NewMail { account: "a1", priority };
        let mut settings = AppSettings::default();
        assert!(settings.announces(mail(false), 10, 12 * 60));

        settings.quiet_hours = true;
        for (minute, quiet) in [(22 * 60 - 1, false), (22 * 60, true), (0, true), (7 * 60, false)] {
            assert_eq!(settings.announces(mail(true), 10, minute), !quiet, "{minute}");
        }
        assert!(settings.announces(Notice::Trouble, 10, 0), "trouble is never held back");

        settings.quiet_hours = false;
        settings.focus_until = 100;
        assert!(!settings.announces(mail(false), 10, 0));
        assert!(settings.announces(mail(true), 10, 0));
        assert!(settings.announces(mail(false), 100, 0), "Focus Mode ends by itself");

        settings.muted_accounts = vec!["a1".into()];
        assert!(!settings.announces(mail(true), 100, 0));
        settings.notifications = false;
        assert!(!settings.announces(Notice::Trouble, 100, 0));
    }

    #[test]
    fn width_bounds_are_inclusive() {
        let width = |w| SettingsPatch { message_list_width: Some(w), ..Default::default() };
        assert!(width(280).validate().is_ok());
        assert!(width(640).validate().is_ok());
        assert_eq!(width(279).validate(), Err(SettingsValidationError::MessageListWidth(279)));
        assert!(width(641).validate().is_err());
    }
}
