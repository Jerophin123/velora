use std::{
    collections::{BTreeSet, HashSet},
    time::Duration,
};

use serde::Serialize;
use tauri::{AppHandle, Emitter, Runtime};
use tokio::sync::broadcast::error::RecvError;
use velora_app_core::{Event, MailChange as CoreChange, Services};
use velora_domain::{AccountStatus, MailboxRole};
use velora_settings::AppSettings;

use super::{
    event_payloads::{
        CORE_EVENT, CoreEvent, CoreNews, EVENT_VERSION, MailChange, SETTINGS_UPDATED,
        SettingsUpdated,
    },
    notifications,
};
use crate::tray;

/// During a large synchronisation the core reports changes many times per second.
const CALM: Duration = Duration::from_millis(250);

fn emit<R: Runtime>(app: &AppHandle<R>, name: &str, payload: impl Serialize + Clone) {
    if let Err(error) = app.emit(name, payload) {
        tracing::warn!(%error, event = name, "could not emit event");
    }
}

/// Tells every window about the new settings. The change is already stored, so a failed emit is
/// logged rather than reported as a failed command.
pub fn settings_updated<R: Runtime>(app: &AppHandle<R>, settings: &AppSettings) {
    emit(
        app,
        SETTINGS_UPDATED,
        SettingsUpdated { version: EVENT_VERSION, settings: settings.clone() },
    );
}

pub fn news<R: Runtime>(app: &AppHandle<R>, event: CoreNews) {
    emit(app, CORE_EVENT, CoreEvent { version: EVENT_VERSION, event });
}

fn change_of(change: CoreChange) -> MailChange {
    match change {
        CoreChange::Added => MailChange::Added,
        CoreChange::Removed => MailChange::Removed,
        CoreChange::Flags => MailChange::Flags,
        CoreChange::Content => MailChange::Content,
        CoreChange::Sorted => MailChange::Sorted,
        CoreChange::Mailboxes => MailChange::Mailboxes,
        CoreChange::Other => MailChange::Other,
    }
}

/// What changed since the interface was last told.
#[derive(Default)]
struct Pending {
    mail: BTreeSet<MailChange>,
    outbox: bool,
    follow_ups: bool,
    accounts: bool,
}

impl Pending {
    /// After events were missed, everything has to be looked at again.
    fn all() -> Self {
        Self { mail: [MailChange::Other].into(), outbox: true, follow_ups: true, accounts: true }
    }

    async fn tell(&mut self, app: &AppHandle, mail: &Services) {
        let Self { mail: changes, outbox, follow_ups, accounts } = std::mem::take(self);
        if accounts {
            news(app, CoreNews::AccountsChanged);
        }
        if !changes.is_empty() {
            let counts = changes.iter().any(|change| *change != MailChange::Content);
            news(app, CoreNews::MailChanged { changes: changes.into_iter().collect() });
            if counts {
                show_unread(app, mail).await;
            }
        }
        if outbox {
            news(app, CoreNews::OutboxChanged);
        }
        if follow_ups {
            news(app, CoreNews::FollowUpsChanged);
        }
    }
}

fn count<T>(list: &[T]) -> u32 {
    list.len().try_into().unwrap_or(u32::MAX)
}

/// Passes events from the core to the interface and the operating system until the core stops.
pub async fn forward(app: AppHandle, mail: Services) {
    let mut events = mail.engine().subscribe();
    let mut pending = Pending::all();
    let mut signed_out = HashSet::new();
    let mut tick = tokio::time::interval(CALM);
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    loop {
        let event = tokio::select! {
            _ = tick.tick() => {
                pending.tell(&app, &mail).await;
                continue;
            }
            event = events.recv() => event,
        };
        match event {
            Ok(Event::MailChanged(change)) => drop(pending.mail.insert(change_of(change))),
            Ok(Event::OutboxChanged) => pending.outbox = true,
            Ok(Event::FollowUpsChanged) => pending.follow_ups = true,
            Ok(Event::AccountsChanged) => pending.accounts = true,
            Ok(Event::Status { account, status }) => {
                // Every retry reports this again, but once is enough.
                let refused = matches!(status, AccountStatus::NeedsAuth { .. });
                if status == AccountStatus::Idle {
                    signed_out.remove(&account);
                } else if refused && signed_out.insert(account.clone()) {
                    notifications::sign_in_needed(&app, &mail, &account).await;
                }
                news(&app, CoreNews::AccountStatus { account_id: account, status });
            }
            Ok(Event::NewMail { messages }) => {
                notifications::new_mail(&app, &mail, &messages).await;
            }
            Ok(Event::Reminder { messages }) => {
                news(&app, CoreNews::Reminder { count: count(&messages) });
                notifications::snooze_ended(&app, &mail, &messages).await;
            }
            Ok(Event::FollowUpsDue { follow_ups }) => {
                let reply_to = notifications::follow_ups_due(&app, &mail, &follow_ups).await;
                news(&app, CoreNews::FollowUpsDue { count: count(&follow_ups), reply_to });
            }
            Ok(Event::MessageSent { scheduled, subject }) => {
                if scheduled {
                    notifications::scheduled_sent(&app, &subject);
                }
                news(&app, CoreNews::MessageSent { scheduled, subject });
            }
            Ok(Event::SendFailed { draft, subject, error }) => {
                notifications::send_failed(&app, &subject);
                news(&app, CoreNews::SendFailed { draft_id: draft, subject, error });
            }
            Err(RecvError::Lagged(_)) => pending = Pending::all(),
            Err(RecvError::Closed) => return,
        }
    }
}

async fn show_unread(app: &AppHandle, mail: &Services) {
    let Ok(mailboxes) = mail.mailboxes().await else { return };
    let inboxes = mailboxes.iter().filter(|mailbox| mailbox.role == Some(MailboxRole::Inbox));
    tray::show_unread(app, inboxes.map(|mailbox| mailbox.unread).sum());
}
