//! # velora-app-core
//!
//! **Responsibility:** composition root. Builds services from infrastructure and owns startup and
//! shutdown, independently of any user interface.

mod application;
mod restore;

pub use application::{AppConfig, Application, StartupError};
pub use velora_application_services::{
    ErrorKind, Event, MailChange, ServiceError, Services, accounts, assistant, compose, keys, mail,
    maintenance, reading, settings::SettingsServiceError, workspace,
};
pub use velora_storage::StorageError;
