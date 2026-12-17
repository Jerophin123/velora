//! Commands that read or write files. The person always chooses the place in a system dialog; the
//! interface never sees or supplies a path.

use std::path::PathBuf;

use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder, FilePath};
use tokio::sync::oneshot;
use velora_app_core::reading::AttachmentFile;
use velora_domain::{AttachmentId, MessageId};

use crate::{
    error::{CommandError, ErrorCode},
    lifecycle::MAIN_WINDOW,
    state::AppState,
};

fn dialog(app: &AppHandle) -> FileDialogBuilder<tauri::Wry> {
    let dialog = app.dialog().file();
    match app.get_webview_window(MAIN_WINDOW) {
        Some(window) => dialog.set_parent(&window),
        None => dialog,
    }
}

fn path(file: FilePath) -> Option<PathBuf> {
    file.into_path().ok()
}

pub async fn choose_files(app: &AppHandle) -> Vec<PathBuf> {
    let (answer, chosen) = oneshot::channel();
    dialog(app).pick_files(move |files| drop(answer.send(files)));
    chosen.await.ok().flatten().unwrap_or_default().into_iter().filter_map(path).collect()
}

async fn choose_file(app: &AppHandle, title: &str) -> Option<PathBuf> {
    let (answer, chosen) = oneshot::channel();
    dialog(app).set_title(title).pick_file(move |file| drop(answer.send(file)));
    chosen.await.ok().flatten().and_then(path)
}

async fn choose_folder(app: &AppHandle, title: &str) -> Option<PathBuf> {
    let (answer, chosen) = oneshot::channel();
    dialog(app).set_title(title).pick_folder(move |folder| drop(answer.send(folder)));
    chosen.await.ok().flatten().and_then(path)
}

async fn choose_target(app: &AppHandle, name: &str) -> Option<PathBuf> {
    let (answer, chosen) = oneshot::channel();
    dialog(app).set_file_name(name).save_file(move |file| drop(answer.send(file)));
    chosen.await.ok().flatten().and_then(path)
}

async fn write(path: &std::path::Path, data: &[u8], from_email: bool) -> Result<(), CommandError> {
    tokio::fs::write(path, data).await.map_err(|error| {
        tracing::warn!(%error, "could not save a file");
        CommandError::new(ErrorCode::Storage, "The file could not be saved there.")
    })?;
    // Windows warns before it runs a file that carries this mark, as it does for downloads.
    if cfg!(windows) && from_email {
        let mut mark = path.as_os_str().to_owned();
        mark.push(":Zone.Identifier");
        if let Err(error) = tokio::fs::write(&mark, "[ZoneTransfer]\r\nZoneId=3\r\n").await {
            // Not every file system can store it.
            tracing::info!(%error, "could not mark a saved attachment");
        }
    }
    Ok(())
}

async fn save(app: &AppHandle, file: AttachmentFile) -> Result<bool, CommandError> {
    let Some(target) = choose_target(app, &file.name).await else { return Ok(false) };
    write(&target, &file.data, true).await?;
    Ok(true)
}

/// Returns false if the person changed their mind.
#[tauri::command]
pub async fn attachment_save(
    app: AppHandle,
    state: State<'_, AppState>,
    id: AttachmentId,
) -> Result<bool, CommandError> {
    save(&app, state.mail()?.attachment_file(&id).await?).await
}

/// Saves several attachments into one folder, without replacing anything there.
#[tauri::command]
pub async fn attachments_save(
    app: AppHandle,
    state: State<'_, AppState>,
    ids: Vec<AttachmentId>,
) -> Result<bool, CommandError> {
    let Some(folder) = choose_folder(&app, "Save attachments").await else { return Ok(false) };
    for id in ids {
        let file = state.mail()?.attachment_file(&id).await?;
        let mut target = folder.join(&file.name);
        for copy in 2.. {
            if !tokio::fs::try_exists(&target).await.unwrap_or(false) {
                break;
            }
            let (stem, extension) = file.name.rsplit_once('.').unwrap_or((&file.name, ""));
            let dot = if extension.is_empty() { "" } else { "." };
            target = folder.join(format!("{stem} ({copy}){dot}{extension}"));
        }
        write(&target, &file.data, true).await?;
    }
    Ok(true)
}

#[tauri::command]
pub async fn message_save(
    app: AppHandle,
    state: State<'_, AppState>,
    id: MessageId,
) -> Result<bool, CommandError> {
    save(&app, state.mail()?.message_source(&id).await?).await
}

#[tauri::command]
pub async fn key_import(
    app: AppHandle,
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<bool, CommandError> {
    let Some(file) = choose_file(&app, "Import an OpenPGP key").await else { return Ok(false) };
    let unreadable = || CommandError::new(ErrorCode::Validation, "This file could not be read.");
    let size = tokio::fs::metadata(&file).await.map_err(|_| unreadable())?.len();
    if size > 4 * 1024 * 1024 {
        return Err(CommandError::new(
            ErrorCode::Validation,
            "This file is too large to be a key.",
        ));
    }
    let data = tokio::fs::read(&file).await.map_err(|_| unreadable())?;
    state.mail()?.key_import(&data, &passphrase).await?;
    Ok(true)
}

#[tauri::command]
pub async fn key_export(
    app: AppHandle,
    state: State<'_, AppState>,
    fingerprint: String,
    private: bool,
) -> Result<bool, CommandError> {
    let key = state.mail()?.key_export(&fingerprint, private).await?;
    let name = if private { "private-key.asc" } else { "public-key.asc" };
    let Some(target) = choose_target(&app, name).await else { return Ok(false) };
    write(&target, key.expose().as_bytes(), false).await?;
    Ok(true)
}

/// Writes a backup into a folder that the person chooses. `name` carries the local date.
#[tauri::command]
pub async fn backup_create(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<bool, CommandError> {
    let Some(folder) = choose_folder(&app, "Where should the backup go?").await else {
        return Ok(false);
    };
    state.mail()?.backup(&folder, &name).await?;
    Ok(true)
}

/// Checks a backup and restarts with it. Returns false if the person changed their mind.
#[tauri::command]
pub async fn backup_restore(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<bool, CommandError> {
    let Some(folder) = choose_folder(&app, "Choose a VELORA backup").await else {
        return Ok(false);
    };
    let application = state.application()?;
    application.mail().restore_prepare(&folder, &application.restore_staging()).await?;
    app.request_restart();
    Ok(true)
}
