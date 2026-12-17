/// Why a server operation failed. Messages are written for people and never contain secrets.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MailError {
    /// The connection could not be made or broke. Worth retrying.
    #[error("Could not reach the server: {0}")]
    Network(String),
    /// The server did not prove who it is. Never bypassed.
    #[error("The server’s security certificate could not be verified: {0}")]
    Certificate(String),
    /// The user name, password or sign-in was rejected.
    #[error("The server rejected the sign-in: {0}")]
    Auth(String),
    /// The server is busy or limiting requests. Worth retrying.
    #[error("The server is temporarily unavailable: {0}")]
    Busy(String),
    /// The server understood and said no.
    #[error("The server refused: {0}")]
    Refused(String),
    /// The server does not offer something VELORA needs.
    #[error("The server does not support {0}")]
    Unsupported(String),
    /// The server's answer made no sense.
    #[error("Unexpected answer from the server: {0}")]
    Protocol(String),
}

impl MailError {
    /// Trying again later can help without the person doing anything.
    pub fn is_temporary(&self) -> bool {
        matches!(self, Self::Network(_) | Self::Busy(_) | Self::Protocol(_))
    }
}

impl From<std::io::Error> for MailError {
    fn from(error: std::io::Error) -> Self {
        let tls = error.get_ref().and_then(|inner| inner.downcast_ref::<rustls::Error>());
        match tls {
            Some(rustls::Error::InvalidCertificate(reason)) => {
                Self::Certificate(format!("{reason:?}"))
            }
            _ => Self::Network(error.to_string()),
        }
    }
}

/// Why a message was not sent, or may not have been.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SendError {
    /// It certainly did not go out.
    #[error("{0}")]
    NotSent(#[from] MailError),
    /// The connection broke after the content was handed over. Sending again could duplicate it.
    #[error(
        "The connection was lost while sending, so this message may or may not have been sent."
    )]
    Uncertain,
}
