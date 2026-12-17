use tauri::{
    App, AppHandle, Manager,
    menu::{MenuBuilder, MenuItemBuilder},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{
    events::{event_bus, event_payloads::CoreNews},
    lifecycle,
    state::AppState,
};

const ID: &str = "main";

/// Adds the tray icon. Some Linux desktops have no tray, so a failure is not fatal.
pub fn create(app: &App) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItemBuilder::with_id(id, text).build(app);
    let menu = MenuBuilder::new(app)
        .items(&[
            &item("open", "Open VELORA")?,
            &item("compose", "New message")?,
            &item("sync", "Check for mail")?,
        ])
        .separator()
        .item(&item("quit", "Quit")?)
        .build()?;
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip("VELORA")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => lifecycle::focus_main_window(app),
            "compose" => {
                lifecycle::focus_main_window(app);
                event_bus::news(app, CoreNews::Compose);
            }
            "sync" => {
                if let Ok(mail) = app.state::<AppState>().mail() {
                    mail.engine().sync_now(None);
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                lifecycle::focus_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// The icon is there exactly while closing the window keeps VELORA running.
pub fn update(app: &AppHandle) {
    let visible = app.state::<AppState>().settings().keep_running;
    if let Some(tray) = app.tray_by_id(ID)
        && let Err(error) = tray.set_visible(visible)
    {
        tracing::warn!(%error, "could not show the tray icon");
    }
}

pub fn exists(app: &AppHandle) -> bool {
    app.tray_by_id(ID).is_some()
}

pub fn show_unread(app: &AppHandle, unread: u32) {
    if let Some(tray) = app.tray_by_id(ID) {
        let text =
            if unread == 0 { "VELORA".to_owned() } else { format!("VELORA – {unread} unread") };
        let _ = tray.set_tooltip(Some(text));
    }
    // The dock on macOS and some Linux desktops. Windows has no equivalent.
    if let Some(window) = app.get_webview_window(lifecycle::MAIN_WINDOW) {
        let _ = window.set_badge_count((unread > 0).then_some(i64::from(unread)));
    }
}
