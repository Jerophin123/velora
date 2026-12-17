use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use url::Url;
use velora_platform::HostInfo;

use crate::{
    commands::update_commands::{Updates, updates},
    error::CommandError,
    events::{event_bus, event_payloads::CoreNews, notifications},
    state::AppState,
};

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct SystemStatus {
    pub app_version: String,
    pub os: String,
    pub arch: String,
    pub core: CoreStatus,
    pub updates: Updates,
}

#[derive(Debug, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "state", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum CoreStatus {
    Ready {
        #[cfg_attr(test, ts(type = "number"))]
        schema_version: i64,
        sqlite_version: String,
    },
    Failed {
        message: String,
    },
}

/// Works even when the application core failed to start, so the interface can explain why.
#[tauri::command]
pub fn system_status(app: AppHandle, state: State<'_, AppState>) -> SystemStatus {
    let host = HostInfo::current();
    let core = match state.startup() {
        Ok(application) => {
            let diagnostics = application.diagnostics();
            CoreStatus::Ready {
                schema_version: diagnostics.schema_version,
                sqlite_version: diagnostics.sqlite_version.clone(),
            }
        }
        Err(message) => CoreStatus::Failed { message: message.to_owned() },
    };
    SystemStatus {
        app_version: app.package_info().version.to_string(),
        os: host.os.to_owned(),
        arch: host.arch.to_owned(),
        core,
        updates: updates(),
    }
}

/// Opens web links in the system browser and email links as a new message. Everything else is
/// ignored, because some schemes start programs.
pub fn follow_link(app: &AppHandle, url: Url) {
    match url.scheme() {
        "http" | "https" => {
            if let Err(error) = app.opener().open_url(url, None::<&str>) {
                tracing::warn!(%error, "could not open the browser");
            }
        }
        "mailto" => {
            let app = app.clone();
            tauri::async_runtime::spawn(async move {
                let state = app.state::<AppState>();
                let Ok(mail) = state.mail() else { return };
                match mail.draft_from_link(url.as_str()).await {
                    Ok(draft) => event_bus::news(&app, CoreNews::OpenDraft { draft_id: draft.id }),
                    Err(error) => tracing::warn!(%error, "could not start a message from a link"),
                }
            });
        }
        scheme => tracing::info!(scheme, "did not follow a link"),
    }
}

/// For the interface's own links, such as a provider's help page.
#[tauri::command]
pub fn link_open(app: AppHandle, url: Url) {
    follow_link(&app, url);
}

/// Whether the system shows VELORA's notifications. `None` if it does not say.
#[tauri::command]
pub fn notice_state(app: AppHandle) -> Option<bool> {
    notifications::allowed(&app)
}

/// Shows an example, whatever is in front.
#[tauri::command]
pub fn notice_test(app: AppHandle) {
    notifications::show_example(&app);
}

/// Opens the page of Windows where its notifications are switched on and off.
#[tauri::command]
pub fn notice_settings_open(app: AppHandle) -> Result<(), CommandError> {
    if !cfg!(windows) {
        return Err(CommandError::unavailable("Please open the settings of your system."));
    }
    app.opener().open_url("ms-settings:notifications", None::<&str>).map_err(|error| {
        tracing::warn!(%error, "could not open the settings of Windows");
        CommandError::unavailable("The settings of Windows could not be opened.")
    })
}
