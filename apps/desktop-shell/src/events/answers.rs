//! Does what a person chose on a notification.

use jiff::{Timestamp, tz::TimeZone};
use tauri::{AppHandle, Manager};
use velora_app_core::{ServiceError, Services, compose::QuickReply, mail::MessageAction};
use velora_domain::{MessageSummary, now_ms};
use velora_platform::ToastResponse;
use velora_settings::NotifyAction;

use super::{
    event_bus,
    event_payloads::CoreNews,
    notifications::{self, About},
};
use crate::{lifecycle, state::AppState};

/// The name and the text of a button.
pub const fn button(action: NotifyAction) -> (&'static str, &'static str) {
    match action {
        NotifyAction::Star => ("star", "Star"),
        NotifyAction::Delete => ("delete", "Delete"),
        NotifyAction::Archive => ("archive", "Archive"),
        NotifyAction::MarkRead => ("read", "Mark as read"),
    }
}

pub async fn follow(app: AppHandle, about: About, response: ToastResponse) {
    let Ok(mail) = app.state::<AppState>().mail().cloned() else { return };
    let About::Message(message) = about else {
        lifecycle::focus_main_window(&app);
        if matches!(about, About::Messages) {
            event_bus::news(&app, CoreNews::OpenInbox);
        }
        return;
    };
    let done = match response {
        ToastResponse::Opened => {
            lifecycle::focus_main_window(&app);
            event_bus::news(&app, CoreNews::OpenMessage { message_id: message.id });
            return;
        }
        ToastResponse::Replied(text) => reply(&app, &mail, &message, &text).await,
        ToastResponse::Pressed(name) => {
            let action = match name.as_str() {
                "star" => MessageAction::Star { on: true },
                "delete" => MessageAction::Trash,
                "archive" => MessageAction::Archive,
                "read" => MessageAction::Read { on: true },
                _ => return,
            };
            mail.messages_act(&[message.id], &action, None).await.map(drop)
        }
    };
    if let Err(error) = done {
        tracing::warn!(%error, "a notification could not be followed");
        notifications::show(&app, "That did not work", &error.to_string());
    }
}

async fn reply(
    app: &AppHandle,
    mail: &Services,
    message: &MessageSummary,
    text: &str,
) -> Result<(), ServiceError> {
    // The quote names the date as this person reads it.
    let when = Timestamp::from_millisecond(message.received_at)
        .map(|at| {
            at.to_zoned_datetime(TimeZone::system()).strftime("%A, %-d %B %Y, %H:%M").to_string()
        })
        .unwrap_or_default();
    let undo = app.state::<AppState>().settings().undo_send_seconds;
    let send_at = (undo > 0).then(|| now_ms() + i64::from(undo) * 1000);
    match mail.quick_reply(&message.id, text, &when, send_at).await? {
        QuickReply::Queued => {
            let read = MessageAction::Read { on: true };
            mail.messages_act(std::slice::from_ref(&message.id), &read, None).await?;
        }
        QuickReply::Review(draft_id) => {
            lifecycle::focus_main_window(app);
            event_bus::news(app, CoreNews::OpenDraft { draft_id });
        }
    }
    Ok(())
}
