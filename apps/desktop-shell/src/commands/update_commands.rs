//! Updates of VELORA itself. Their address and public key are in `tauri.conf.json`.

use std::time::Duration;

use serde::Serialize;
use tauri::{
    AppHandle,
    utils::{config::BundleType, platform::bundle_type},
};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{
    error::{CommandError, ErrorCode},
    lifecycle,
};

/// How new versions arrive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum Updates {
    /// VELORA finds and installs them.
    Here,
    /// The package manager of the system owns the files.
    System,
    /// This copy was not installed from a package.
    Off,
}

pub fn updates() -> Updates {
    #[cfg(feature = "test-support")]
    if std::env::var_os(TEST_ADDRESS).is_some() {
        return Updates::Here;
    }
    match bundle_type() {
        Some(BundleType::Deb | BundleType::Rpm) => Updates::System,
        Some(_) => Updates::Here,
        None => Updates::Off,
    }
}

#[cfg(feature = "test-support")]
const TEST_ADDRESS: &str = "VELORA_TEST_UPDATES";

/// Looks for updates on this computer instead. Their signature is still checked.
#[cfg(feature = "test-support")]
pub fn use_test_address(config: &mut tauri::Config) {
    if let Some(updater) = config.plugins.0.get_mut("updater")
        && let Ok(address) = std::env::var(TEST_ADDRESS)
    {
        updater["endpoints"] = serde_json::json!([address]);
        updater["dangerousInsecureTransportProtocol"] = true.into();
    }
}

/// Installs the newest release at once, for the workflow that tries real updates.
#[cfg(feature = "test-support")]
pub fn install_for_test(app: &AppHandle) {
    if std::env::var_os("VELORA_TEST_INSTALL").is_some() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(error) = update_install(app).await {
                tracing::error!(?error, "the update failed");
            }
        });
    }
}

async fn find_update(app: &AppHandle) -> Result<Option<Update>, CommandError> {
    if updates() != Updates::Here {
        return Err(CommandError::unavailable("This copy of VELORA does not update itself."));
    }
    let found =
        async { app.updater_builder().timeout(Duration::from_secs(30)).build()?.check().await };
    found.await.map_err(|error| {
        tracing::warn!(%error, "could not look for updates");
        CommandError::new(ErrorCode::Network, "VELORA could not look for updates.")
    })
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
        CommandError::new(
            ErrorCode::Network,
            "The update could not be downloaded or verified. Nothing was changed.",
        )
    })?;
    tracing::info!(version = %update.version, "installing an update");
    let failed = |error: &dyn std::fmt::Display| {
        tracing::error!(%error, "an update could not be installed");
        CommandError::unavailable("The update could not be installed. Please restart VELORA.")
    };
    let handle = app.clone();
    // Both wait, which is not allowed where commands run.
    let installed = tauri::async_runtime::spawn_blocking(move || {
        // On Windows the installer ends this process, so everything has to be finished first.
        lifecycle::stop(&handle);
        update.install(bytes)
    });
    installed.await.map_err(|error| failed(&error))?.map_err(|error| failed(&error))?;
    app.request_restart();
    Ok(())
}
