use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

use async_trait::async_trait;
use tokio::sync::Notify;
use velora_domain::{Envelope, Flags, RemoteMailbox};

use crate::Result;

/// What changed in a mailbox since a previous state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Changes {
    /// The server renumbered the mailbox: every identifier known before is void.
    pub reset: bool,
    /// Identifiers not known yet, newest first.
    pub new: Vec<String>,
    /// Known identifiers that are gone.
    pub gone: Vec<String>,
    /// Current flags of known messages, where they may have changed.
    pub flags: Vec<(String, Flags)>,
    /// Store this once everything above has been applied, and pass it in next time.
    pub state: String,
}

/// A change to one property of a message.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ServerFlag {
    Read,
    Starred,
    Answered,
    Forwarded,
    Keyword(String),
}

/// A signed-in connection to a server that keeps mail in mailboxes.
///
/// After an error for which the connection cannot be used further, callers drop the session and
/// connect again. All identifiers are stable; sequence numbers never leave an adapter.
#[async_trait]
pub trait MailSession: Send {
    /// What the server offers, for the diagnostics page.
    fn capabilities(&self) -> Vec<String>;

    /// Whether [`Self::wait`] hears about changes from the server, rather than asking at intervals.
    fn pushes(&self) -> bool;

    async fn mailboxes(&mut self) -> Result<Vec<RemoteMailbox>>;

    /// Compares a mailbox with what is stored. Without a state, everything is compared.
    async fn changes(
        &mut self,
        mailbox: &str,
        state: Option<&str>,
        known: &HashSet<String>,
    ) -> Result<Changes>;

    /// Headers of messages. Ones that have disappeared are left out.
    async fn envelopes(&mut self, mailbox: &str, uids: &[String]) -> Result<Vec<Envelope>>;

    /// A complete message, or `None` if it has disappeared.
    async fn raw(&mut self, mailbox: &str, uid: &str) -> Result<Option<Vec<u8>>>;

    async fn set_flag(
        &mut self,
        mailbox: &str,
        uids: &[String],
        flag: &ServerFlag,
        on: bool,
    ) -> Result<()>;

    /// Moves messages. Returns their new identifiers as far as the server reports them.
    async fn move_to(
        &mut self,
        mailbox: &str,
        uids: &[String],
        target: &str,
    ) -> Result<HashMap<String, String>>;

    /// Deletes messages for good.
    async fn delete(&mut self, mailbox: &str, uids: &[String]) -> Result<()>;

    /// Uploads a message, marked as read. Returns its identifier if the server reports it.
    async fn append(&mut self, mailbox: &str, raw: &[u8]) -> Result<Option<String>>;

    async fn create_mailbox(&mut self, path: &str) -> Result<()>;
    /// Returns the mailbox's identifier under its new path.
    async fn rename_mailbox(&mut self, mailbox: &str, path: &str) -> Result<String>;
    async fn delete_mailbox(&mut self, mailbox: &str) -> Result<()>;

    /// Waits until the server reports a change to the mailbox, `stop` is notified or the time is
    /// up. Returns whether something changed.
    async fn wait(&mut self, mailbox: &str, timeout: Duration, stop: &Notify) -> Result<bool>;

    async fn close(&mut self);
}
