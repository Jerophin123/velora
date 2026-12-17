use std::path::{Path, PathBuf};

use velora_storage::{Database, StorageError};

use crate::{ErrorKind, Result, ServiceError, Services};

/// Names inside the data folder and inside a backup.
pub const DATABASE_FILE: &str = "velora.sqlite3";
pub const FILES_DIR: &str = "files";

dto! {
    pub struct PendingChange {
        pub id: i64,
        pub account_id: velora_domain::AccountId,
        pub description: String,
        pub error: Option<String>,
        pub created_at: i64,
    }
}

dto! {
    pub struct StorageReport {
        pub messages: u32,
        pub database_bytes: u64,
        pub files_bytes: u64,
        pub pending: Vec<PendingChange>,
    }
}

impl Services {
    pub async fn storage_report(&self) -> Result<StorageReport> {
        let root = self.files.root().to_owned();
        let files = tokio::task::spawn_blocking(move || size_of(&root)).await.unwrap_or(0);
        Ok(StorageReport {
            messages: self.db.message_count().await?,
            database_bytes: self.db.size().await?,
            files_bytes: files,
            pending: self.storage_changes().await?,
        })
    }

    /// Changes that wait for a server or were refused by it.
    pub(crate) async fn storage_changes(&self) -> Result<Vec<PendingChange>> {
        let changes = self.db.operations_summary().await?.into_iter();
        Ok(changes
            .map(|operation| PendingChange {
                id: operation.id,
                account_id: operation.account_id,
                description: describe(&operation.kind).to_owned(),
                error: operation.error,
                created_at: operation.created_at,
            })
            .collect())
    }

    pub async fn refused_clear(&self) -> Result<()> {
        Ok(self.db.operations_clear_refused().await?)
    }

    /// Reads the whole database and compares its internal structures. Returns what is wrong.
    pub async fn integrity_check(&self) -> Result<Vec<String>> {
        Ok(self.db.integrity_check().await?)
    }

    /// Writes a complete copy into a new folder inside `directory`. Passwords and private keys are
    /// not part of it.
    pub async fn backup(&self, directory: &Path, name: &str) -> Result<PathBuf> {
        let target = directory.join(velora_storage::safe_file_name(name));
        let failed = |error: std::io::Error| {
            tracing::warn!(%error, "a backup failed");
            ServiceError::new(ErrorKind::Storage, "The backup could not be written to this folder.")
        };
        tokio::fs::create_dir(&target).await.map_err(failed)?;
        self.db.backup(&target.join(DATABASE_FILE)).await?;
        let (from, to) = (self.files.root().to_owned(), target.join(FILES_DIR));
        tokio::task::spawn_blocking(move || copy_all(&from, &to))
            .await
            .map_err(|_| ServiceError::new(ErrorKind::Storage, "The backup was interrupted."))?
            .map_err(failed)?;
        Ok(target)
    }

    /// Checks a backup and places a copy in `staging`, where the next start finds it. Nothing else
    /// changes until then.
    pub async fn restore_prepare(&self, backup: &Path, staging: &Path) -> Result<()> {
        let invalid = |message: &str| ServiceError::invalid(message);
        let failed = |error: std::io::Error| {
            tracing::warn!(%error, "a backup could not be copied");
            ServiceError::new(ErrorKind::Storage, "The backup could not be copied.")
        };
        if !tokio::fs::try_exists(backup.join(DATABASE_FILE)).await.unwrap_or(false) {
            return Err(invalid("This folder does not contain a VELORA backup."));
        }
        let partial = staging.with_extension("partial");
        for leftover in [staging, &partial] {
            let _ = tokio::fs::remove_dir_all(leftover).await;
        }
        let (from, to) = (backup.to_owned(), partial.clone());
        let copy = move || {
            std::fs::create_dir_all(&to)?;
            std::fs::copy(from.join(DATABASE_FILE), to.join(DATABASE_FILE))?;
            copy_all(&from.join(FILES_DIR), &to.join(FILES_DIR))
        };
        tokio::task::spawn_blocking(copy)
            .await
            .map_err(|_| invalid("The backup could not be copied."))?
            .map_err(failed)?;
        // Opening it checks its integrity and version, and brings an older one up to date.
        match Database::open(&partial.join(DATABASE_FILE)).await {
            Ok(database) => database.close().await,
            Err(error) => {
                let _ = tokio::fs::remove_dir_all(&partial).await;
                return Err(invalid(match error {
                    StorageError::NewerSchema { .. } => {
                        "This backup was made by a newer version of VELORA."
                    }
                    _ => "This backup is damaged.",
                }));
            }
        }
        tokio::fs::rename(&partial, staging).await.map_err(failed)
    }
}

fn describe(kind: &velora_storage::OperationKind) -> &'static str {
    use velora_storage::OperationKind as Kind;
    match kind {
        Kind::Read { on: true } => "Mark as read",
        Kind::Read { on: false } => "Mark as unread",
        Kind::Starred { on: true } => "Star",
        Kind::Starred { on: false } => "Remove star",
        Kind::Answered => "Mark as answered",
        Kind::Forwarded => "Mark as forwarded",
        Kind::Keyword { .. } => "Change a label",
        Kind::Move => "Move",
        Kind::Append => "Store a sent message",
        Kind::Delete => "Delete",
    }
}

fn size_of(directory: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(directory) else { return 0 };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => size_of(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |facts| facts.len()),
            _ => 0,
        })
        .sum()
}

/// Copies plain files and folders. Links are skipped, so a backup cannot point elsewhere.
fn copy_all(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    let entries = match std::fs::read_dir(from) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        entries => entries?,
    };
    for entry in entries {
        let entry = entry?;
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_all(&entry.path(), &to.join(entry.file_name()))?;
        } else if kind.is_file() {
            match std::fs::copy(entry.path(), to.join(entry.file_name())) {
                // Deleted while the copy was running.
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                result => drop(result?),
            }
        }
    }
    Ok(())
}
