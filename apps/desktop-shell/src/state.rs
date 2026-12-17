use std::{
    path::PathBuf,
    sync::{Mutex, PoisonError},
};

use velora_app_core::{Application, Services};
use velora_observability::LogGuard;
use velora_settings::AppSettings;

use crate::error::CommandError;

/// State shared with every command.
pub struct AppState {
    /// A failed start still opens the window, so the user sees what went wrong. The message is
    /// safe to display.
    application: Result<Application, String>,
    log: Mutex<Option<LogGuard>>,
    /// Files that were dropped on the window. The interface only learns how many there are, so it
    /// cannot ask for files the person did not choose.
    dropped: Mutex<Vec<PathBuf>>,
    /// A copy for decisions that cannot wait for storage.
    settings: Mutex<AppSettings>,
}

impl AppState {
    pub fn new(application: Result<Application, String>, log: Option<LogGuard>) -> Self {
        Self {
            application,
            log: Mutex::new(log),
            dropped: Mutex::default(),
            settings: Mutex::default(),
        }
    }

    pub fn startup(&self) -> Result<&Application, &str> {
        self.application.as_ref().map_err(String::as_str)
    }

    /// Writes buffered log lines and stops file logging. Tauri ends the process without dropping
    /// managed state, so this must be called explicitly.
    pub fn close_log(&self) {
        drop(self.log.lock().unwrap_or_else(PoisonError::into_inner).take());
    }

    pub fn application(&self) -> Result<&Application, CommandError> {
        self.startup().map_err(CommandError::unavailable)
    }

    pub fn mail(&self) -> Result<&Services, CommandError> {
        Ok(self.application()?.mail())
    }

    pub fn set_dropped(&self, paths: Vec<PathBuf>) {
        *self.dropped.lock().unwrap_or_else(PoisonError::into_inner) = paths;
    }

    pub fn take_dropped(&self) -> Vec<PathBuf> {
        std::mem::take(&mut self.dropped.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub fn apply(&self, settings: &AppSettings) {
        self.settings.lock().unwrap_or_else(PoisonError::into_inner).clone_from(settings);
    }

    pub fn settings(&self) -> AppSettings {
        self.settings.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }
}
