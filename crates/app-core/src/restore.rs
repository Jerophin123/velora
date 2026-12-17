//! Replacing the data folder's content with a backup that was prepared while VELORA was running.

use std::{io, path::Path};

use velora_application_services::maintenance::{DATABASE_FILE, FILES_DIR};

/// Where a checked backup waits for the next start.
pub(crate) const STAGING: &str = "restore";
/// What was there before the last restore. Kept until the next one, in case it was a mistake.
const REPLACED: &str = "before-restore";

/// Puts a waiting backup in place. Returns whether there was one.
///
/// The old database moves away before the new one arrives, and the staging folder goes last, so an
/// interruption at any point continues correctly at the next start.
pub(crate) fn apply(data_dir: &Path) -> io::Result<bool> {
    let staging = data_dir.join(STAGING);
    if !staging.is_dir() {
        return Ok(false);
    }
    let replaced = data_dir.join(REPLACED);
    if staging.join(DATABASE_FILE).exists() {
        let log = |name: &str| format!("{DATABASE_FILE}{name}");
        if data_dir.join(DATABASE_FILE).exists() {
            remove(&replaced)?;
            std::fs::create_dir_all(&replaced)?;
            // The write-ahead log belongs to the old database and would damage the new one.
            for name in [log("-wal"), log("-shm"), FILES_DIR.to_owned(), DATABASE_FILE.to_owned()] {
                rename(&data_dir.join(&name), &replaced.join(&name))?;
            }
        }
        rename(&staging.join(FILES_DIR), &data_dir.join(FILES_DIR))?;
        rename(&staging.join(DATABASE_FILE), &data_dir.join(DATABASE_FILE))?;
    }
    remove(&staging)?;
    Ok(true)
}

fn rename(from: &Path, to: &Path) -> io::Result<()> {
    if from.exists() { std::fs::rename(from, to) } else { Ok(()) }
}

fn remove(directory: &Path) -> io::Result<()> {
    if directory.exists() { std::fs::remove_dir_all(directory) } else { Ok(()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swaps_in_a_prepared_backup_and_keeps_what_was_there() {
        let dir = tempfile::tempdir().unwrap();
        let at = |path: &str| dir.path().join(path);
        let write = |path: &str, text: &str| {
            std::fs::create_dir_all(at(path).parent().unwrap()).unwrap();
            std::fs::write(at(path), text).unwrap();
        };
        write("velora.sqlite3", "old");
        write("velora.sqlite3-wal", "old log");
        write("files/messages/a", "old message");
        assert!(!apply(dir.path()).unwrap());

        write("restore/velora.sqlite3", "new");
        write("restore/files/messages/b", "new message");
        assert!(apply(dir.path()).unwrap());
        assert_eq!(std::fs::read_to_string(at("velora.sqlite3")).unwrap(), "new");
        assert!(!at("velora.sqlite3-wal").exists());
        assert!(at("files/messages/b").exists() && !at("files/messages/a").exists());
        assert_eq!(std::fs::read_to_string(at("before-restore/velora.sqlite3")).unwrap(), "old");
        assert!(!at("restore").exists());

        // Interrupted after the old database moved away.
        write("restore/velora.sqlite3", "newer");
        std::fs::remove_file(at("velora.sqlite3")).unwrap();
        assert!(apply(dir.path()).unwrap());
        assert_eq!(std::fs::read_to_string(at("velora.sqlite3")).unwrap(), "newer");
        assert!(at("before-restore/velora.sqlite3").exists());
    }
}
