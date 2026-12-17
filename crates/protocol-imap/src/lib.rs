//! # velora-protocol-imap
//!
//! **Responsibility:** the IMAP4 adapter: connecting, mailboxes, incremental changes, message
//! operations and IDLE.

mod names;
mod session;
mod uids;

pub use session::ImapSession;
