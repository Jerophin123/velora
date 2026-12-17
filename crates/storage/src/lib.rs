//! # velora-storage
//!
//! **Responsibility:** everything VELORA keeps on disk: the SQLite database, its migrations, and the
//! files for messages and attachments.

mod accounts;
mod activity;
mod crypto_keys;
mod database;
mod drafts;
mod files;
mod follow_ups;
mod incoming;
mod lists;
mod mutations;
mod operations;
mod organise;
mod people;
mod settings_repository;
mod sorting;
mod statistics;

pub use crypto_keys::StoredKey;
pub use database::{Database, DatabaseDiagnostics, StorageError};
pub use files::{FileStore, safe_file_name};
pub use follow_ups::Unanswered;
pub use incoming::StoredMailbox;
pub use lists::MessageFacts;
pub use operations::{Operation, OperationKind, OperationSummary};
pub use settings_repository::SqliteSettingsRepository;
pub use sorting::{Sorted, Unsorted};

pub type Result<T, E = StorageError> = std::result::Result<T, E>;

/// Reads a stored enum, treating an unknown value as damage rather than guessing.
fn decode<T>(value: &str, parse: impl Fn(&str) -> Option<T>) -> Result<T> {
    parse(value).ok_or_else(|| StorageError::Value(value.to_owned()))
}
