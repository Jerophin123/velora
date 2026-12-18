//! Notifications of macOS and Linux, through the notification plugin: the same as on Windows, with
//! the mail sound, the buttons chosen in the settings and a click that opens the message. Only the
//! field to reply in is Windows' own.
//!
//! Built on every system, so that it is checked everywhere, and used where Windows' own are not.
#![cfg_attr(windows, allow(dead_code))]

use std::{
    collections::BTreeMap,
    sync::{
        Mutex, PoisonError,
        atomic::{AtomicI32, Ordering},
    },
};

use tauri::{AppHandle, Manager};
use tauri_plugin_notification::{Action, ActionPerformed, ActionType, NotificationExt};
use velora_platform::ToastResponse;

use super::{answers, notifications::About};
use crate::state::AppState;

/// The system's sound for new mail: the default alert on macOS, and the sound theme's name for it
/// on Linux.
const MAIL_SOUND: &str = if cfg!(target_os = "macos") {
    "NSUserNotificationDefaultSoundName"
} else {
    "message-new-email"
};

/// The buttons of a notification about one message.
const MESSAGE: &str = "message";

/// What the latest notifications lead to, by their number. Older ones stop answering.
const KEEP: usize = 64;
static SHOWN: Mutex<BTreeMap<i32, About>> = Mutex::new(BTreeMap::new());
static NEXT: AtomicI32 = AtomicI32::new(1);

pub(super) fn show(app: &AppHandle, title: &str, body: &str, about: About, sound: bool) {
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    let notices = app.notification();
    let mut builder = notices.builder().id(id).title(title).body(body);
    if sound {
        builder = builder.sound(MAIL_SOUND);
    }
    if matches!(about, About::Message(_)) {
        let settings = app.state::<AppState>().settings();
        let buttons = settings.notify_actions.iter().map(|action| {
            let (name, text) = answers::button(*action);
            Action::builder(name, text).build()
        });
        // Registered again each time, so that the buttons follow the settings.
        let kind = ActionType::builder(MESSAGE).actions(buttons.collect()).build();
        if notices.register_action_types(vec![kind]).is_ok() {
            builder = builder.action_type_id(MESSAGE);
        }
    }
    {
        let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
        shown.insert(id, about);
        while shown.len() > KEEP {
            shown.pop_first();
        }
    }
    if let Err(error) = builder.show() {
        tracing::warn!(%error, "could not show a notification");
    }
}

/// Follows clicks and buttons. Notifications shown before this was called report nothing.
pub(super) fn listen(app: &AppHandle) {
    let handle = app.clone();
    let listened = app.notification().on_action(move |performed: &ActionPerformed| {
        let Some(id) = performed.notification().map(|notification| notification.id()) else {
            return;
        };
        let about = SHOWN.lock().unwrap_or_else(PoisonError::into_inner).get(&id).cloned();
        let Some(about) = about else { return };
        let response = match performed.action_id() {
            "tap" => ToastResponse::Opened,
            name => ToastResponse::Pressed(name.to_owned()),
        };
        tauri::async_runtime::spawn(answers::follow(handle.clone(), about, response));
    });
    if let Err(error) = listened {
        tracing::warn!(%error, "notifications cannot be answered");
    }
}

/// Takes notifications away whose buttons stop working when VELORA ends, where the system allows.
pub(super) fn clear(app: &AppHandle) {
    let _ = app.notification().remove_all_active();
}
