use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;
use velora_settings::{AppSettings, SettingsPatch};

use crate::{error::CommandError, events::event_bus, lifecycle, state::AppState, tray};

fn apply(app: &AppHandle, state: &AppState, settings: &AppSettings) {
    state.apply(settings);
    tray::update(app);
    event_bus::settings_updated(app, settings);
}

#[tauri::command]
pub async fn settings_get(state: State<'_, AppState>) -> Result<AppSettings, CommandError> {
    Ok(state.application()?.settings().get().await?)
}

#[tauri::command]
pub async fn settings_update(
    app: AppHandle,
    state: State<'_, AppState>,
    patch: SettingsPatch,
) -> Result<AppSettings, CommandError> {
    let theme_changed = patch.theme.is_some();
    let settings = state.application()?.settings_update(patch).await?;
    if theme_changed {
        lifecycle::apply_theme(&app, settings.theme);
    }
    apply(&app, &state, &settings);
    Ok(settings)
}

#[tauri::command]
pub async fn settings_reset(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, CommandError> {
    let settings = state.application()?.settings_reset().await?;
    lifecycle::apply_theme(&app, settings.theme);
    apply(&app, &state, &settings);
    Ok(settings)
}

fn autostart_failed(error: tauri_plugin_autostart::Error) -> CommandError {
    tracing::warn!(%error, "could not read or change autostart");
    CommandError::unavailable("The system did not allow this change.")
}

#[tauri::command]
pub fn autostart_get(app: AppHandle) -> Result<bool, CommandError> {
    app.autolaunch().is_enabled().map_err(autostart_failed)
}

#[tauri::command]
pub fn autostart_set(app: AppHandle, on: bool) -> Result<(), CommandError> {
    let autostart = app.autolaunch();
    if on { autostart.enable() } else { autostart.disable() }.map_err(autostart_failed)
}
