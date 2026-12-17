//! # velora-protocol-core
//!
//! **Responsibility:** what every mail protocol adapter shares: the session trait, errors, secrets
//! and TLS connections.

mod error;
mod secret;
mod session;
mod stream;
mod tls;

pub use error::{MailError, SendError};
pub use secret::{Credentials, Secret};
pub use session::{Changes, MailSession, ServerFlag};
pub use stream::MailStream;
pub use tls::{CONNECT_TIMEOUT, Tls};

pub type Result<T, E = MailError> = std::result::Result<T, E>;
