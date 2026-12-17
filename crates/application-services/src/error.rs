use velora_auth::{CredentialStoreError, OAuthError};
use velora_domain::ValidationError;
use velora_protocol_core::MailError;
use velora_security::pgp::PgpError;
use velora_storage::StorageError;
use velora_sync_engine::SyncError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// The input was rejected; nothing changed.
    Validation,
    /// Something refers to an item that no longer exists.
    NotFound,
    /// The item is being used, for example a message that is being sent.
    Busy,
    Storage,
    Network,
    /// A server rejected the sign-in.
    Auth,
    /// A server refused or does not support what was asked.
    Server,
    Credentials,
    Crypto,
}

/// The message is written for people. It never contains paths, SQL or secrets.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct ServiceError {
    pub kind: ErrorKind,
    pub message: String,
}

pub type Result<T, E = ServiceError> = std::result::Result<T, E>;

impl ServiceError {
    pub(crate) fn new(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into() }
    }

    pub(crate) fn invalid(message: impl Into<String>) -> Self {
        Self::new(ErrorKind::Validation, message)
    }
}

impl From<StorageError> for ServiceError {
    fn from(error: StorageError) -> Self {
        match error {
            StorageError::NotFound => Self::new(ErrorKind::NotFound, "This item no longer exists."),
            StorageError::Busy => Self::new(ErrorKind::Busy, "This message is being sent."),
            StorageError::OtherAccount => {
                Self::invalid("Messages can only be moved within their own account.")
            }
            StorageError::Duplicate => Self::invalid("Something with this name already exists."),
            error => {
                tracing::error!(error = &error as &dyn std::error::Error, "local storage failed");
                let message = match error {
                    StorageError::File { .. } => "A stored file could not be read or written.",
                    StorageError::Corrupt => "The local database is damaged.",
                    _ => "The local database could not be read or changed.",
                };
                Self::new(ErrorKind::Storage, message)
            }
        }
    }
}

impl From<MailError> for ServiceError {
    fn from(error: MailError) -> Self {
        let kind = match error {
            MailError::Network(_) | MailError::Busy(_) => ErrorKind::Network,
            MailError::Auth(_) => ErrorKind::Auth,
            _ => ErrorKind::Server,
        };
        Self::new(kind, error.to_string())
    }
}

impl From<SyncError> for ServiceError {
    fn from(error: SyncError) -> Self {
        match error {
            SyncError::Mail(error) => error.into(),
            SyncError::Storage(error) => error.into(),
        }
    }
}

impl From<OAuthError> for ServiceError {
    fn from(error: OAuthError) -> Self {
        match error {
            OAuthError::Connection(error) => error.into(),
            error => Self::new(ErrorKind::Auth, error.to_string()),
        }
    }
}

impl From<CredentialStoreError> for ServiceError {
    fn from(error: CredentialStoreError) -> Self {
        tracing::error!(%error, "the credential store failed");
        Self::new(
            ErrorKind::Credentials,
            "The system’s credential store is not available, so VELORA cannot keep your password safely.",
        )
    }
}

fn sentence(text: &str) -> String {
    let mut chars = text.chars();
    let first = chars.next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
    format!("{first}{}.", chars.as_str().trim_end_matches('.'))
}

impl From<ValidationError> for ServiceError {
    fn from(error: ValidationError) -> Self {
        Self::invalid(sentence(&error.to_string()))
    }
}

impl From<PgpError> for ServiceError {
    fn from(error: PgpError) -> Self {
        Self::new(ErrorKind::Crypto, sentence(&error.to_string()))
    }
}
