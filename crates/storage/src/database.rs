use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use sqlx::{
    ConnectOptions, Connection, SqlitePool,
    migrate::{MigrateError, Migrator},
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};

static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");

const READER_CONNECTIONS: u32 = 4;
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("could not create the data directory {path}")]
    Directory { path: PathBuf, source: std::io::Error },
    #[error("the database failed its integrity check")]
    Corrupt,
    #[error("the database was created by a newer version of VELORA (schema {found})")]
    NewerSchema { found: i64 },
    #[error("database migration failed")]
    Migration(#[source] MigrateError),
    #[error("database operation failed")]
    Sqlx(#[source] sqlx::Error),
    #[error("the item no longer exists")]
    NotFound,
    #[error("the item is in use")]
    Busy,
    #[error("a message can only move within its own account")]
    OtherAccount,
    #[error("something with this name already exists")]
    Duplicate,
    #[error("a stored value is not valid: {0}")]
    Value(String),
    #[error("could not access the file {path}")]
    File { path: PathBuf, source: std::io::Error },
}

impl From<serde_json::Error> for StorageError {
    fn from(error: serde_json::Error) -> Self {
        Self::Value(error.to_string())
    }
}

impl From<sqlx::Error> for StorageError {
    fn from(error: sqlx::Error) -> Self {
        // SQLITE_CORRUPT and SQLITE_NOTADB; the low byte of an extended code is the primary one.
        let code = error.as_database_error().and_then(|e| e.code()?.parse::<i32>().ok());
        match code.map(|code| code & 0xff) {
            Some(11 | 26) => Self::Corrupt,
            _ if error.as_database_error().is_some_and(|e| e.is_unique_violation()) => {
                Self::Duplicate
            }
            _ => Self::Sqlx(error),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseDiagnostics {
    pub schema_version: i64,
    pub sqlite_version: String,
}

/// Handle to the local database. Cloning is cheap and shares the connections.
///
/// SQLite allows one writer at a time, so all writes queue on a single connection instead of
/// racing for the lock. Reads use a separate pool that is opened read-only.
#[derive(Debug, Clone)]
pub struct Database {
    writer: SqlitePool,
    reader: SqlitePool,
}

impl Database {
    /// Opens the database, creating it if needed, then checks and migrates it.
    pub async fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent)
                .await
                .map_err(|source| StorageError::Directory { path: parent.to_owned(), source })?;
        }

        let options = SqliteConnectOptions::new()
            .filename(path)
            .foreign_keys(true)
            .busy_timeout(BUSY_TIMEOUT)
            .synchronous(SqliteSynchronous::Normal)
            // Deleted mail and drafts must not stay readable in unused parts of the file.
            .pragma("secure_delete", "ON");

        let writer = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(
                options.clone().create_if_missing(true).journal_mode(SqliteJournalMode::Wal),
            )
            .await?;

        if let Err(error) = Self::prepare(&writer).await {
            writer.close().await;
            return Err(error);
        }

        let reader = SqlitePoolOptions::new()
            .max_connections(READER_CONNECTIONS)
            .connect_with(options.read_only(true))
            .await?;

        Ok(Self { writer, reader })
    }

    async fn prepare(writer: &SqlitePool) -> Result<(), StorageError> {
        let check: String = sqlx::query_scalar("PRAGMA quick_check(1)").fetch_one(writer).await?;
        if check != "ok" {
            return Err(StorageError::Corrupt);
        }
        MIGRATOR.run(writer).await.map_err(|error| match error {
            MigrateError::VersionMissing(found) => StorageError::NewerSchema { found },
            other => StorageError::Migration(other),
        })
    }

    pub(crate) fn writer(&self) -> &SqlitePool {
        &self.writer
    }

    pub(crate) fn reader(&self) -> &SqlitePool {
        &self.reader
    }

    pub async fn diagnostics(&self) -> Result<DatabaseDiagnostics, StorageError> {
        let (schema_version, sqlite_version) = sqlx::query_as(
            "SELECT COALESCE(MAX(version), 0), sqlite_version() FROM _sqlx_migrations",
        )
        .fetch_one(&self.reader)
        .await?;
        Ok(DatabaseDiagnostics { schema_version, sqlite_version })
    }

    /// Writes a consistent copy to a new file while the application keeps running.
    pub async fn backup(&self, path: &Path) -> Result<(), StorageError> {
        // Not through the writer, which would block every change until the copy is complete.
        let path = path.to_string_lossy().into_owned();
        sqlx::query("VACUUM INTO ?").bind(path).execute(&self.reader).await?;
        Ok(())
    }

    /// Problems found in the whole database. Empty if it is sound.
    pub async fn integrity_check(&self) -> Result<Vec<String>, StorageError> {
        // On a new connection. One that has searched before remembers the layout of the search index,
        // and the check of SQLite then reports damage where the index was only reorganised since.
        let mut connection = self.reader.connect_options().connect().await?;
        let mut problems: Vec<String> =
            sqlx::query_scalar("PRAGMA integrity_check(20)").fetch_all(&mut connection).await?;
        problems.retain(|line| line != "ok");
        let orphans = sqlx::query("PRAGMA foreign_key_check").fetch_all(&mut connection).await?;
        connection.close().await?;
        if !orphans.is_empty() {
            problems.push(format!("{} rows refer to something that does not exist", orphans.len()));
        }
        Ok(problems)
    }

    pub async fn size(&self) -> Result<u64, StorageError> {
        let size: i64 = sqlx::query_scalar(
            "SELECT page_count * page_size FROM pragma_page_count, pragma_page_size",
        )
        .fetch_one(&self.reader)
        .await?;
        Ok(u64::try_from(size).unwrap_or(0))
    }

    /// Waits for running queries, folds the write-ahead log into the database and closes every
    /// connection. SQLite does that by itself only if the writer is the last one to end, and a reader can
    /// take longer. The log would stay, with the text of drafts that were encrypted and sent.
    pub async fn close(&self) {
        self.reader.close().await;
        let emptied: Result<(i64, i64, i64), _> =
            sqlx::query_as("PRAGMA wal_checkpoint(TRUNCATE)").fetch_one(&self.writer).await;
        match emptied {
            Ok((0, ..)) => {}
            Ok(_) => {
                tracing::warn!("the write-ahead log was in use and stays until the next start")
            }
            Err(error) => tracing::warn!(%error, "could not empty the write-ahead log"),
        }
        self.writer.close().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn temp_database() -> (tempfile::TempDir, Database) {
        let dir = tempfile::tempdir().unwrap();
        let database = Database::open(&dir.path().join("nested/velora.sqlite3")).await.unwrap();
        (dir, database)
    }

    #[tokio::test]
    async fn enables_wal_foreign_keys_and_fts5() {
        let (_dir, db) = temp_database().await;
        let journal: String =
            sqlx::query_scalar("PRAGMA journal_mode").fetch_one(db.writer()).await.unwrap();
        assert_eq!(journal, "wal");
        for pool in [db.writer(), db.reader()] {
            let on: i64 = sqlx::query_scalar("PRAGMA foreign_keys").fetch_one(pool).await.unwrap();
            assert_eq!(on, 1);
        }
        let fts5: i64 = sqlx::query_scalar("SELECT sqlite_compileoption_used('ENABLE_FTS5')")
            .fetch_one(db.reader())
            .await
            .unwrap();
        assert_eq!(fts5, 1);
        db.close().await;
    }

    #[tokio::test]
    async fn the_check_raises_no_false_alarm_after_searches() {
        let (_dir, db) = temp_database().await;
        for round in 0..300_i64 {
            let mut tx = db.writer().begin().await.unwrap();
            // A message is indexed when it arrives, and again when its text is downloaded.
            for id in [round, round / 2] {
                sqlx::query("DELETE FROM message_fts WHERE rowid = ?")
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .unwrap();
                sqlx::query("INSERT INTO message_fts (rowid, subject) VALUES (?, ?)")
                    .bind(id)
                    .bind(format!("hello word{round}"))
                    .execute(&mut *tx)
                    .await
                    .unwrap();
            }
            tx.commit().await.unwrap();
            if round % 7 == 0 {
                sqlx::query("SELECT rowid FROM message_fts WHERE message_fts MATCH 'hello'")
                    .fetch_all(db.reader())
                    .await
                    .unwrap();
            }
            if round % 5 == 0 {
                assert_eq!(db.integrity_check().await.unwrap(), Vec::<String>::new(), "{round}");
            }
        }
        db.close().await;
    }

    #[tokio::test]
    async fn closing_empties_the_log_even_if_a_reader_is_still_open() {
        let (dir, db) = temp_database().await;
        let mut late = db.reader().connect_options().connect().await.unwrap();
        sqlx::query("SELECT COUNT(*) FROM messages").execute(&mut late).await.unwrap();
        db.close().await;
        let log = dir.path().join("nested/velora.sqlite3-wal");
        assert_eq!(std::fs::metadata(log).map_or(0, |file| file.len()), 0);
        late.close().await.unwrap();
    }

    #[tokio::test]
    async fn reader_pool_cannot_write() {
        let (_dir, db) = temp_database().await;
        let result = sqlx::query("DELETE FROM app_preferences").execute(db.reader()).await;
        assert!(result.is_err());
        db.close().await;
    }

    #[tokio::test]
    async fn reopening_is_idempotent_and_leaves_no_wal_behind() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("velora.sqlite3");
        for _ in 0..2 {
            let db = Database::open(&path).await.unwrap();
            assert_eq!(db.diagnostics().await.unwrap().schema_version, 6);
            db.close().await;
        }
        assert!(!dir.path().join("velora.sqlite3-wal").exists());
    }

    #[tokio::test]
    async fn upgrading_keeps_accounts_and_their_servers() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("velora.sqlite3");
        let old = Migrator::with_migrations(
            MIGRATOR.iter().filter(|migration| migration.version <= 2).cloned().collect(),
        );
        let options = SqliteConnectOptions::new().filename(&path).create_if_missing(true);
        let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
        old.run(&pool).await.unwrap();
        sqlx::raw_sql(
            "INSERT INTO accounts (id, position, name, email, provider, protocol, auth, username, sync_days)
             VALUES ('a', 1, 'Work', 'ann@example.org', 'custom', 'imap', 'password', 'ann', 30);
             INSERT INTO account_endpoints VALUES ('a', 'incoming', 'in.example.org', 993, 'tls'),
                                                  ('a', 'outgoing', 'out.example.org', 587, 'startTls');",
        )
        .execute(&pool)
        .await
        .unwrap();
        pool.close().await;

        let db = Database::open(&path).await.unwrap();
        let account = db.accounts().await.unwrap().remove(0).config;
        assert_eq!(
            (account.incoming.host.as_str(), account.incoming.port),
            ("in.example.org", 993)
        );
        assert_eq!(account.outgoing.unwrap().host, "out.example.org");
        assert_eq!(account.outgoing_sign_in, velora_domain::OutgoingSignIn::Same);
        db.close().await;
    }

    #[tokio::test]
    async fn refuses_a_database_from_a_newer_version() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("velora.sqlite3");
        let db = Database::open(&path).await.unwrap();
        sqlx::query(
            "INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time)
             VALUES (9999, 'future', 1, x'00', 0)",
        )
        .execute(db.writer())
        .await
        .unwrap();
        db.close().await;

        let error = Database::open(&path).await.unwrap_err();
        assert!(matches!(error, StorageError::NewerSchema { found: 9999 }), "{error:?}");
    }

    #[tokio::test]
    async fn refuses_a_file_that_is_not_a_database_and_leaves_it_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("velora.sqlite3");
        let contents = b"not a database ".repeat(64);
        std::fs::write(&path, &contents).unwrap();
        assert!(matches!(Database::open(&path).await, Err(StorageError::Corrupt)));
        assert_eq!(std::fs::read(&path).unwrap(), contents);
    }
}
