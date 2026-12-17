use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::{Update, UpdaterExt};
use url::Url;
use velora_platform::HostInfo;

use crate::{
    error::{CommandError, ErrorCode},
    events::{event_bus, event_payloads::CoreNews, notifications},
    lifecycle,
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
    /// Whether this build knows where signed updates come from.
    pub updates: bool,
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
        updates: updates_configured(),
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

/// The public key and address of signed updates, set when a release is built.
const UPDATE_KEY: Option<&str> = option_env!("VELORA_UPDATER_PUBKEY");
const UPDATE_ADDRESS: Option<&str> = option_env!("VELORA_UPDATER_ENDPOINT");

pub fn updates_configured() -> bool {
    UPDATE_KEY.is_some_and(|key| !key.is_empty())
        && UPDATE_ADDRESS.is_some_and(|url| !url.is_empty())
}

async fn find_update(app: &AppHandle) -> Result<Option<Update>, CommandError> {
    let (Some(key), Some(address)) = (UPDATE_KEY, UPDATE_ADDRESS) else {
        return Err(CommandError::unavailable("This build cannot update itself."));
    };
    let failed = |error: &dyn std::fmt::Display| {
        tracing::warn!(%error, "could not look for updates");
        CommandError::new(ErrorCode::Network, "VELORA could not look for updates.")
    };
    let address = Url::parse(address).map_err(|error| failed(&error))?;
    let updater =
        app.updater_builder().pubkey(key).endpoints(vec![address]).map_err(|e| failed(&e))?;
    updater.build().map_err(|e| failed(&e))?.check().await.map_err(|e| failed(&e))
}

/// The version that is available, if it is newer than this one.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<String>, CommandError> {
    Ok(find_update(&app).await?.map(|update| update.version))
}

/// Downloads the update, checks its signature, installs it and restarts.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), CommandError> {
    let Some(update) = find_update(&app).await? else { return Ok(()) };
    let bytes = update.download(|_, _| {}, || {}).await.map_err(|error| {
        tracing::warn!(%error, "an update could not be downloaded or verified");
        CommandError::new(ErrorCode::Network, "The update could not be downloaded or verified.")
    })?;
    // On Windows the installer ends this process, so everything has to be finished first.
    lifecycle::stop(&app);
    update.install(bytes).map_err(|error| {
        tracing::error!(%error, "an update could not be installed");
        CommandError::unavailable("The update could not be installed.")
    })?;
    app.request_restart();
    Ok(())
}
