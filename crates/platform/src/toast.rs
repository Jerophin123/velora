//! Notifications of Windows with buttons and a field to answer in.

use std::{
    collections::VecDeque,
    sync::{Mutex, PoisonError},
};

use windows::{
    Data::Xml::Dom::XmlDocument,
    Foundation::{IPropertyValue, TypedEventHandler},
    UI::Notifications::{
        NotificationSetting, ToastActivatedEventArgs, ToastNotification, ToastNotificationManager,
        ToastNotifier,
    },
    core::{HSTRING, IInspectable, Interface, Result},
};

const REPLY: &str = "reply";
/// Windows reports clicks only while the notification is in memory, also when it already moved to
/// the notification centre. The oldest are let go.
const KEPT: usize = 50;

static SHOWN: Mutex<VecDeque<ToastNotification>> = Mutex::new(VecDeque::new());

pub struct Toast<'a> {
    pub title: &'a str,
    pub body: &'a str,
    /// The first words of a message. May be empty.
    pub preview: &'a str,
    /// Plays the mail sound of Windows, which people can change in its sound settings.
    pub mail_sound: bool,
    /// Offers a field to answer in, with this text while it is empty.
    pub reply: Option<&'a str>,
    /// What a press reports, and the text on the button. Windows shows five at most, with the one
    /// that sends the reply and the one that dismisses the notification.
    pub buttons: &'a [(&'a str, &'a str)],
}

/// What a person did with a notification.
#[derive(Debug, PartialEq, Eq)]
pub enum ToastResponse {
    Opened,
    Replied(String),
    Pressed(String),
}

/// `app_id` is the identifier the installer registered, under which Windows shows the notification.
pub fn show_toast(
    app_id: &str,
    toast: &Toast<'_>,
    respond: impl Fn(ToastResponse) + Send + Sync + 'static,
) -> Result<()> {
    let document = XmlDocument::new()?;
    document.LoadXml(&HSTRING::from(xml(toast)))?;
    let notification = ToastNotification::CreateToastNotification(&document)?;
    notification.Activated(&TypedEventHandler::<ToastNotification, IInspectable>::new(
        move |_, args| {
            if let Some(args) = args.as_ref() {
                respond(response(&args.cast()?)?);
            }
            Ok(())
        },
    ))?;
    notifier(app_id)?.Show(&notification)?;
    let mut shown = SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if shown.len() == KEPT {
        shown.pop_front();
    }
    shown.push_back(notification);
    Ok(())
}

/// Takes all notifications away. Without the application their buttons would do nothing.
pub fn clear_toasts(app_id: &str) -> Result<()> {
    let shown = std::mem::take(&mut *SHOWN.lock().unwrap_or_else(PoisonError::into_inner));
    if shown.is_empty() {
        return Ok(());
    }
    let notifier = notifier(app_id)?;
    // One that was dismissed or followed is gone already, which counts as an error.
    for notification in shown {
        let _ = notifier.Hide(&notification);
    }
    Ok(())
}

/// Whether the settings of Windows let this program show notifications. "Do not disturb" is not
/// part of this, because Windows does not tell programs about it.
pub fn toasts_allowed(app_id: &str) -> Result<bool> {
    Ok(notifier(app_id)?.Setting()? == NotificationSetting::Enabled)
}

fn notifier(app_id: &str) -> Result<ToastNotifier> {
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(app_id))
}

fn response(args: &ToastActivatedEventArgs) -> Result<ToastResponse> {
    let pressed = args.Arguments()?.to_string();
    Ok(match pressed.as_str() {
        "" => ToastResponse::Opened,
        REPLY => {
            let text = args.UserInput()?.Lookup(&HSTRING::from(REPLY))?;
            ToastResponse::Replied(text.cast::<IPropertyValue>()?.GetString()?.to_string())
        }
        _ => ToastResponse::Pressed(pressed),
    })
}

fn xml(toast: &Toast<'_>) -> String {
    let mut actions = String::new();
    if let Some(hint) = toast.reply {
        actions += &format!(
            r#"<input id="{REPLY}" type="text" placeHolderContent="{}"/><action content="Send" arguments="{REPLY}" hint-inputId="{REPLY}"/>"#,
            escape(hint)
        );
    }
    for (name, label) in toast.buttons {
        actions +=
            &format!(r#"<action content="{}" arguments="{}"/>"#, escape(label), escape(name));
    }
    if !actions.is_empty() {
        actions += r#"<action activationType="system" content="Dismiss" arguments="dismiss"/>"#;
    }
    let mut preview = String::new();
    if !toast.preview.is_empty() {
        preview = format!(r#"<text hint-maxLines="2">{}</text>"#, escape(toast.preview));
    }
    let audio = if toast.mail_sound {
        r#"<audio src="ms-winsoundevent:Notification.Mail"/>"#
    } else {
        r#"<audio silent="true"/>"#
    };
    format!(
        r#"<toast><visual><binding template="ToastGeneric"><text hint-maxLines="1">{}</text><text hint-maxLines="1">{}</text>{preview}</binding></visual><actions>{actions}</actions>{audio}</toast>"#,
        escape(toast.title),
        escape(toast.body),
    )
}

/// Subjects and names come from strangers, and XML has no place at all for control characters.
fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '&' => escaped += "&amp;",
            '<' => escaped += "&lt;",
            '>' => escaped += "&gt;",
            '"' => escaped += "&quot;",
            '\'' => escaped += "&apos;",
            '\u{fffe}' | '\u{ffff}' => {}
            c if c.is_control() => escaped.push(' '),
            c => escaped.push(c),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_from_strangers_cannot_add_anything() {
        let toast = Toast {
            title: r#"Eve"/><audio src="x"/>"#,
            body: "</text><action content='Pay' arguments='pay'/>\u{0}\u{1b}\u{ffff}",
            preview: "]]></text>",
            mail_sound: true,
            reply: Some("Reply to <Eve>"),
            buttons: &[("archive", "Archive"), ("trash", "Delete")],
        };
        let document = XmlDocument::new().unwrap();
        document.LoadXml(&HSTRING::from(xml(&toast))).unwrap();
        let count = |tag: &str| {
            document.GetElementsByTagName(&HSTRING::from(tag)).unwrap().Length().unwrap()
        };
        assert_eq!((count("action"), count("audio"), count("text")), (4, 1, 3));
        assert!(xml(&toast).contains("Notification.Mail"));
    }
}
