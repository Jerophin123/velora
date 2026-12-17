use serde::Serialize;
use velora_app_core::{ErrorKind, ServiceError, SettingsServiceError, StartupError, StorageError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    /// The input was rejected; nothing changed.
    Validation,
    /// The item no longer exists.
    NotFound,
    /// The item is being used at the moment.
    Busy,
    /// Local storage failed.
    Storage,
    /// A server could not be reached.
    Network,
    /// A server rejected the sign-in.
    Auth,
    /// A server refused or does not support the request.
    Server,
    /// The system's credential store failed.
    Credentials,
    /// A message could not be encrypted, signed or opened.
    Crypto,
    /// The application core did not start, or a function is not part of this build.
    Unavailable,
}

/// The only error shape the interface receives. `message` is safe to show: it never contains
/// paths, SQL or message content. The full cause goes to the log.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
pub struct CommandError {
    pub code: ErrorCode,
    pub message: String,
}

impl CommandError {
    pub fn new(code: ErrorCode, message: &str) -> Self {
        Self { code, message: message.to_owned() }
    }

    pub fn unavailable(message: &str) -> Self {
        Self::new(ErrorCode::Unavailable, message)
    }
}

impl From<ServiceError> for CommandError {
    fn from(error: ServiceError) -> Self {
        let code = match error.kind {
            ErrorKind::Validation => ErrorCode::Validation,
            ErrorKind::NotFound => ErrorCode::NotFound,
            ErrorKind::Busy => ErrorCode::Busy,
            ErrorKind::Storage => ErrorCode::Storage,
            ErrorKind::Network => ErrorCode::Network,
            ErrorKind::Auth => ErrorCode::Auth,
            ErrorKind::Server => ErrorCode::Server,
            ErrorKind::Credentials => ErrorCode::Credentials,
            ErrorKind::Crypto => ErrorCode::Crypto,
        };
        Self { code, message: error.message }
    }
}

impl From<SettingsServiceError> for CommandError {
    fn from(error: SettingsServiceError) -> Self {
        match error {
            SettingsServiceError::Validation(error) => {
                Self { code: ErrorCode::Validation, message: error.to_string() }
            }
            SettingsServiceError::Storage(error) => {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "settings command failed"
                );
                Self::new(ErrorCode::Storage, "Your settings could not be read or saved.")
            }
        }
    }
}

/// Turns a startup failure into something the user can act on.
pub fn startup_message(error: &StartupError) -> String {
    let error = match error {
        StartupError::Storage(error) => error,
        StartupError::Restore(_) => {
            return "The backup could not be put in place. Your previous data has not been \
                    deleted. The log file has the details."
                .to_owned();
        }
        StartupError::Connections(_) => {
            return "Secure connections could not be prepared on this computer. The log file has \
                    the details."
                .to_owned();
        }
    };
    match error {
        StorageError::NewerSchema { .. } => {
            "Your data was last used by a newer version of VELORA. Install the latest version to \
             open it."
        }
        StorageError::Corrupt => {
            "The local database is damaged. VELORA has not changed it, so you can still restore a \
             backup."
        }
        StorageError::Directory { .. } => {
            "VELORA cannot create its data folder. Check that your user account can write to it."
        }
        _ => "The local database could not be opened. The log file has the details.",
    }
    .to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_messages_do_not_leak_paths() {
        let error = StartupError::Storage(StorageError::Directory {
            path: "/home/someone/private".into(),
            source: std::io::Error::other("denied"),
        });
        assert!(!startup_message(&error).contains("someone"));
    }

    #[test]
    fn errors_serialise_to_the_documented_shape() {
        let json = serde_json::to_value(CommandError::unavailable("nope")).unwrap();
        assert_eq!(json, serde_json::json!({ "code": "unavailable", "message": "nope" }));
    }
}
