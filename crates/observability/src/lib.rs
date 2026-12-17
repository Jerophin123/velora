//! # velora-observability
//!
//! **Responsibility:** structured logging setup and log retention.
//!
//! Logs are JSON lines in a daily file. Never log message content, addresses, credentials or
//! tokens: log internal identifiers, counts and error kinds instead.

use std::path::{Path, PathBuf};

use tracing_appender::{
    non_blocking::WorkerGuard,
    rolling::{RollingFileAppender, Rotation},
};
use tracing_subscriber::{EnvFilter, Layer, layer::SubscriberExt, util::SubscriberInitExt};

/// Environment variable that overrides the log filter, using `tracing` directive syntax.
pub const FILTER_ENV: &str = "VELORA_LOG";
const DEFAULT_FILTER: &str = "warn,velora=info";
/// Libraries that write credentials or message content to their logs at finer levels. No filter
/// can turn those on.
const CONFIDENTIAL: &[&str] = &[
    "async_imap",
    "h2",
    "hyper",
    "hyper_util",
    "imap_proto",
    "lettre",
    "mail_parser",
    "pgp",
    "reqwest",
    "rustls",
    "sqlx",
];
const RETAINED_FILES: usize = 7;

#[derive(Debug, thiserror::Error)]
pub enum LoggingError {
    #[error("could not create the log directory {path}")]
    Directory { path: PathBuf, source: std::io::Error },
    #[error("could not open the log file")]
    Appender(#[from] tracing_appender::rolling::InitError),
    #[error("logging was already initialised")]
    AlreadyInitialised(#[from] tracing_subscriber::util::TryInitError),
}

/// Flushes buffered log lines when dropped. Keep it alive for the life of the process.
#[must_use = "dropping the guard stops file logging"]
pub struct LogGuard {
    _worker: WorkerGuard,
}

/// Installs the global subscriber. `mirror_to_stderr` also prints readable lines for development.
pub fn init(directory: &Path, mirror_to_stderr: bool) -> Result<LogGuard, LoggingError> {
    std::fs::create_dir_all(directory)
        .map_err(|source| LoggingError::Directory { path: directory.to_owned(), source })?;

    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("velora")
        .filename_suffix("log")
        .max_log_files(RETAINED_FILES)
        .build(directory)?;
    let (writer, worker) = tracing_appender::non_blocking(appender);

    let mut filter = EnvFilter::try_from_env(FILTER_ENV).unwrap_or_else(|_| DEFAULT_FILTER.into());
    // It comments on the mistakes in the HTML of every other message.
    if let Ok(directive) = "html5ever=error".parse() {
        filter = filter.add_directive(directive);
    }
    for library in CONFIDENTIAL {
        if let Ok(directive) = format!("{library}=warn").parse() {
            filter = filter.add_directive(directive);
        }
    }
    let file = tracing_subscriber::fmt::layer().json().with_writer(writer);
    let console = mirror_to_stderr
        .then(|| tracing_subscriber::fmt::layer().with_writer(std::io::stderr).boxed());

    tracing_subscriber::registry().with(console).with(file).with(filter).try_init()?;
    Ok(LogGuard { _worker: worker })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_json_lines_and_rejects_a_second_init() {
        let dir = tempfile::tempdir().unwrap();
        let guard = init(dir.path(), false).unwrap();
        // The default filter must match every workspace crate, all of which start with `velora_`.
        tracing::info!(target: "velora_test", count = 3, "probe");
        tracing::info!(target: "some_dependency", "noise");
        assert!(matches!(init(dir.path(), false), Err(LoggingError::AlreadyInitialised(_))));
        drop(guard);

        let contents: String = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| std::fs::read_to_string(entry.unwrap().path()).unwrap())
            .collect();
        assert!(contents.contains(r#""message":"probe""#), "{contents}");
        assert!(contents.contains(r#""count":3"#), "{contents}");
        assert!(!contents.contains("noise"), "{contents}");
    }
}
