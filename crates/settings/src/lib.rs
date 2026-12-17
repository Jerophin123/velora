//! # velora-settings
//!
//! **Responsibility:** the application settings model, its validation and the repository port.
//!
//! To add a setting, add one line to `settings!` in `model.rs`. Storage is keyed by field name, so no
//! migration is needed.

mod model;
mod repository;

pub use model::{
    AppSettings, AssistantMode, AssistantService, Density, HomeSection, MESSAGE_LIST_WIDTH,
    MailNotifications, Notice, NotifyAction, ReadingPane, ReadingSize, SettingsPatch,
    SettingsValidationError, SetupStep, StartScreen, ThemePreference, UNDO_SEND_SECONDS,
};
pub use repository::{SettingsEntry, SettingsRepository, SettingsRepositoryError};
