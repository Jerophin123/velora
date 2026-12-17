//! # velora-protocol-jmap
//!
//! **Responsibility:** the JMAP adapter (RFC 8620 and 8621): session discovery, incremental
//! changes, message operations, submission and push.

mod client;
mod session;

pub use session::JmapSession;
