//! Decides what the operating system shows, following the person's preferences.

use tauri::{AppHandle, Manager};
use velora_app_core::Services;
use velora_domain::{AccountId, FollowUpId, MessageId, MessageSummary, now_ms};
use velora_settings::Notice;

#[cfg(windows)]
use super::answers;
use crate::{lifecycle, state::AppState};

fn wants(app: &AppHandle, notice: Notice<'_>) -> bool {
    let time = jiff::ZonedDateTime::now();
    let minute = u16::try_from(i32::from(time.hour()) * 60 + i32::from(time.minute())).unwrap_or(0);
    app.state::<AppState>().settings().announces(notice, now_ms(), minute)
}

/// What a notification leads to.
#[derive(Clone)]
pub(super) enum About {
    /// Something to look at in the window.
    Window,
    Messages,
    Message(Box<MessageSummary>),
}

/// More messages than this at once become one notification.
const APART: usize = 3;

pub(super) fn show(app: &AppHandle, title: &str, body: &str) {
    show_about(app, title, body, About::Window, false);
}

/// Shows what new mail will look and sound like.
pub fn show_example(app: &AppHandle) {
    let sound = app.state::<AppState>().settings().notify_sound;
    show_about(
        app,
        "VELORA",
        "Notifications work. New mail will look like this.",
        About::Window,
        sound,
    );
}

/// Whether the system lets VELORA show notifications. `None` if it does not say.
pub fn allowed(app: &AppHandle) -> Option<bool> {
    #[cfg(windows)]
    return velora_platform::toasts_allowed(&app_id(app)).ok();
    #[cfg(not(windows))]
    {
        let _ = app;
        None
    }
}

#[cfg(windows)]
fn show_about(app: &AppHandle, title: &str, body: &str, about: About, sound: bool) {
    use velora_platform::{Toast, show_toast};

    let hint = match &about {
        About::Message(message) => Some(format!("Reply to {}", message.from.email)),
        _ => None,
    };
    let settings = app.state::<AppState>().settings();
    let buttons: Vec<_> = settings.notify_actions.iter().map(|a| answers::button(*a)).collect();
    let toast = Toast {
        title,
        body,
        preview: if let About::Message(message) = &about { &message.preview } else { "" },
        mail_sound: sound,
        reply: hint.as_deref(),
        buttons: if hint.is_some() { &buttons } else { &[] },
    };
    let handle = app.clone();
    let target = about.clone();
    let respond = move |response| {
        tauri::async_runtime::spawn(answers::follow(handle.clone(), target.clone(), response));
    };
    if let Err(error) = show_toast(&app_id(app), &toast, respond) {
        tracing::warn!(%error, "could not show a notification");
    }
}

#[cfg(not(windows))]
fn show_about(app: &AppHandle, title: &str, body: &str, about: About, sound: bool) {
    super::plugin_notices::show(app, title, body, about, sound);
}

/// Windows shows notifications only for identifiers that an installer registered, so programs
/// under development borrow the one of PowerShell.
#[cfg(windows)]
fn app_id(app: &AppHandle) -> String {
    if cfg!(debug_assertions) {
        return r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe"
            .into();
    }
    app.config().identifier.clone()
}

/// Follows what people do with notifications. Windows' own report to each of them instead.
#[cfg(not(windows))]
pub fn listen(app: &AppHandle) {
    super::plugin_notices::listen(app);
}

/// Takes notifications away whose buttons stop working when VELORA ends.
pub fn clear(app: &AppHandle) {
    #[cfg(windows)]
    if let Err(error) = velora_platform::clear_toasts(&app_id(app)) {
        tracing::warn!(%error, "could not clear the notifications");
    }
    #[cfg(not(windows))]
    super::plugin_notices::clear(app);
}

fn subject_of(message: &MessageSummary) -> &str {
    if message.subject.is_empty() { "(No subject)" } else { &message.subject }
}

/// Messages that arrive or come back are announced with the mail sound, each of them: Windows puts
/// a silent notification straight into its notification centre, without showing it.
fn show_messages(app: &AppHandle, messages: &[MessageSummary], title: &str) {
    let sound = app.state::<AppState>().settings().notify_sound;
    if messages.len() > APART {
        let title = format!("{title}: {} messages", messages.len());
        return show_about(
            app,
            &title,
            &together(messages.iter().map(name_of)),
            About::Messages,
            sound,
        );
    }
    // The newest comes last, so that it is on top.
    for message in messages.iter().rev() {
        let about = About::Message(Box::new(message.clone()));
        show_about(app, name_of(message), subject_of(message), about, sound);
    }
}

fn name_of(message: &MessageSummary) -> &str {
    let from = &message.from;
    if from.name.is_empty() { &from.email } else { &from.name }
}

/// "Ann, Bo, Cy and 2 others"
fn together<'a>(all: impl Iterator<Item = &'a str>) -> String {
    let mut names: Vec<&str> = Vec::new();
    for name in all {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let others = names.len().saturating_sub(APART);
    names.truncate(APART);
    let names = names.join(", ");
    match others {
        0 => names,
        1 => format!("{names} and 1 other"),
        _ => format!("{names} and {others} others"),
    }
}

/// New mail, also while VELORA is in front unless the person does not want that.
pub async fn new_mail(app: &AppHandle, mail: &Services, messages: &[MessageId]) {
    let messages = match mail.unannounced(messages).await {
        Ok(messages) => messages,
        Err(error) => return tracing::warn!(%error, "new mail could not be announced"),
    };
    if !messages.is_empty() {
        super::event_bus::news(
            app,
            super::event_payloads::CoreNews::NewMail {
                messages: messages.iter().map(|m| m.id.clone()).collect(),
            },
        );
    }
    if lifecycle::is_focused(app) && !app.state::<AppState>().settings().notify_in_front {
        return;
    }
    let wanted: Vec<_> = messages
        .into_iter()
        .filter(|message| {
            let account = message.account_id.as_str();
            wants(app, Notice::NewMail { account, priority: message.priority })
        })
        .collect();
    let priority = wanted.iter().all(|message| message.priority);
    show_messages(app, &wanted, if priority { "New priority mail" } else { "New mail" });
}

pub async fn snooze_ended(app: &AppHandle, mail: &Services, messages: &[MessageId]) {
    if !wants(app, Notice::SnoozeEnded) {
        return;
    }
    let mut found = Vec::new();
    for id in messages {
        if let Ok(message) = mail.message_summary(id).await {
            found.push(message);
        }
    }
    show_messages(app, &found, "Snoozed messages are back");
}

pub async fn follow_ups_due(
    app: &AppHandle,
    mail: &Services,
    due: &[FollowUpId],
) -> Option<MessageId> {
    if !wants(app, Notice::FollowUp) {
        return None;
    }
    let follow_ups = mail.follow_ups().await.ok()?;
    let due: Vec<_> = follow_ups.open.iter().filter(|f| due.contains(&f.id)).collect();
    match due.as_slice() {
        [] => {}
        [one] => {
            let subject = if one.subject.is_empty() { "(No subject)" } else { &one.subject };
            if one.kind == velora_domain::FollowUpKind::Respond
                && let Ok(message) = mail.message_summary(&one.message_id).await
            {
                let sound = app.state::<AppState>().settings().notify_sound;
                let about = About::Message(Box::new(message));
                show_about(app, "Time to reply", subject, about, sound);
                return Some(one.message_id.clone());
            }
            show(app, "Time to follow up", subject);
        }
        _ => show(app, "Time to follow up", &format!("{} conversations", due.len())),
    }
    None
}

pub fn scheduled_sent(app: &AppHandle, subject: &str) {
    if wants(app, Notice::ScheduledSent) && !lifecycle::is_focused(app) {
        show(app, "Scheduled message sent", subject);
    }
}

pub fn send_failed(app: &AppHandle, subject: &str) {
    if wants(app, Notice::Trouble) && !lifecycle::is_focused(app) {
        show(app, "A message was not sent", subject);
    }
}

pub async fn sign_in_needed(app: &AppHandle, mail: &Services, account: &AccountId) {
    if !wants(app, Notice::Trouble) || lifecycle::is_focused(app) {
        return;
    }
    let Ok(accounts) = mail.accounts().await else { return };
    if let Some(info) = accounts.iter().find(|info| info.account.id == *account) {
        show(app, "Please sign in again", &info.account.config.email);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn many_senders_are_named_once_and_counted() {
        let name = |names: &[&str]| together(names.iter().copied());
        assert_eq!(name(&["Ann", "Bo", "Ann", "Bo"]), "Ann, Bo");
        assert_eq!(name(&["Ann", "Bo", "Cy", "Di"]), "Ann, Bo, Cy and 1 other");
        assert_eq!(name(&["Ann", "Bo", "Cy", "Di", "Ed"]), "Ann, Bo, Cy and 2 others");
    }
}
