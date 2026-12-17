use std::time::Duration;

use tokio::time::timeout;
use velora_domain::{Account, AccountConfig, Protocol};
use velora_protocol_core::{Credentials, MailError, MailSession, Result, Tls};
use velora_protocol_imap::ImapSession;
use velora_protocol_jmap::JmapSession;
use velora_protocol_pop3::Pop3Session;
use velora_protocol_smtp::SmtpSession;

pub(crate) const CALL: Duration = Duration::from_secs(90);
pub(crate) const DOWNLOAD: Duration = Duration::from_secs(600);

/// Puts a limit on a server call. After this error the session must not be used again.
pub(crate) async fn within<T>(limit: Duration, call: impl Future<Output = Result<T>>) -> Result<T> {
    timeout(limit, call)
        .await
        .unwrap_or_else(|_| Err(MailError::Network("the server did not answer in time".into())))
}

pub(crate) async fn open(
    tls: &Tls,
    config: &AccountConfig,
    credentials: &Credentials,
) -> Result<Box<dyn MailSession>> {
    Ok(match config.protocol {
        Protocol::Imap => {
            Box::new(within(CALL, ImapSession::connect(tls, &config.incoming, credentials)).await?)
        }
        Protocol::Jmap => {
            Box::new(within(CALL, JmapSession::connect(tls, &config.incoming, credentials)).await?)
        }
        Protocol::Pop3 => return Err(MailError::Unsupported("mailboxes".into())),
    })
}

/// What checking an account found out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConnectionReport {
    pub capabilities: Vec<String>,
    pub mailboxes: Option<usize>,
    /// Round trip for signing in and listing, in milliseconds.
    pub incoming_ms: u64,
    /// `None` when sending goes through the incoming server.
    pub outgoing_ms: Option<u64>,
}

/// Signs in to every server of an account, without changing anything there.
///
/// The error says which of the servers failed.
pub async fn check(
    tls: &Tls,
    config: &AccountConfig,
    credentials: &Credentials,
    outgoing: Option<&Credentials>,
) -> Result<ConnectionReport, (velora_domain::Protocol, bool, MailError)> {
    let incoming = |error| (config.protocol, true, error);
    let started = std::time::Instant::now();
    let elapsed =
        |since: std::time::Instant| u64::try_from(since.elapsed().as_millis()).unwrap_or(u64::MAX);
    let (capabilities, mailboxes) = if config.protocol == Protocol::Pop3 {
        let mut session = within(CALL, Pop3Session::connect(tls, &config.incoming, credentials))
            .await
            .map_err(incoming)?;
        within(CALL, session.list()).await.map_err(incoming)?;
        let _ = within(CALL, session.close()).await;
        (vec!["UIDL".to_owned()], None)
    } else {
        let mut session = open(tls, config, credentials).await.map_err(incoming)?;
        let mailboxes = within(CALL, session.mailboxes()).await.map_err(incoming)?;
        session.close().await;
        (session.capabilities(), Some(mailboxes.len()))
    };
    let incoming_ms = elapsed(started);
    let mut outgoing_ms = None;
    if let Some(endpoint) = &config.outgoing {
        let started = std::time::Instant::now();
        let mut session = within(CALL, SmtpSession::connect(tls, endpoint, outgoing))
            .await
            .map_err(|error| (config.protocol, false, error))?;
        session.close().await;
        outgoing_ms = Some(elapsed(started));
    }
    Ok(ConnectionReport { capabilities, mailboxes, incoming_ms, outgoing_ms })
}

/// Sends a finished message through the account's server.
pub(crate) async fn send(
    tls: &Tls,
    account: &Account,
    credentials: Option<&Credentials>,
    from: &str,
    recipients: &[String],
    raw: &[u8],
) -> Result<(), velora_protocol_core::SendError> {
    match &account.config.outgoing {
        Some(endpoint) => {
            let mut session =
                within(CALL, SmtpSession::connect(tls, endpoint, credentials)).await?;
            let result = session.send(from, recipients, raw).await;
            session.close().await;
            result
        }
        None => {
            let credentials =
                credentials.ok_or_else(|| MailError::Auth("you are not signed in".into()))?;
            let mut session =
                within(CALL, JmapSession::connect(tls, &account.config.incoming, credentials))
                    .await?;
            session.send(from, recipients, raw).await
        }
    }
}
