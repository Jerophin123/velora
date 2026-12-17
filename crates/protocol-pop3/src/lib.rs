//! # velora-protocol-pop3
//!
//! **Responsibility:** the POP3 adapter: listing, downloading and deleting messages by their
//! unique identifier.
//!
//! POP3 has no mailboxes, flags or notifications, so it does not implement `MailSession`.

use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use tokio::{
    io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufReader},
    time::timeout,
};
use velora_domain::{Endpoint, Security};
use velora_protocol_core::{Credentials, MailError, MailStream, Result, Tls};

const STEP_TIMEOUT: Duration = Duration::from_secs(60);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);
/// Longer than any line the standard allows, short enough to stop a hostile server.
const MAX_LINE: usize = 64 * 1024;
const MAX_MESSAGE: usize = 200 * 1024 * 1024;

/// A message on the server. The number is only valid during this session and is never stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    number: u32,
    pub uidl: String,
}

pub struct Pop3Session {
    connection: Connection<MailStream>,
}

struct Connection<S> {
    stream: BufReader<S>,
}

impl<S: AsyncRead + AsyncWrite + Unpin> Connection<S> {
    fn new(stream: S) -> Self {
        Self { stream: BufReader::new(stream) }
    }

    async fn line(&mut self) -> Result<Vec<u8>> {
        let mut line = Vec::new();
        loop {
            let available = self.stream.fill_buf().await?;
            if available.is_empty() {
                return Err(MailError::Network("the server closed the connection".into()));
            }
            let end = available.iter().position(|&byte| byte == b'\n').map(|index| index + 1);
            let take = end.unwrap_or(available.len());
            line.extend_from_slice(&available[..take]);
            self.stream.consume(take);
            if end.is_some() {
                break;
            }
            if line.len() > MAX_LINE {
                return Err(MailError::Protocol("a line is too long".into()));
            }
        }
        while line.last().is_some_and(|byte| matches!(byte, b'\r' | b'\n')) {
            line.pop();
        }
        Ok(line)
    }

    async fn reply(&mut self) -> Result<String> {
        let line = timeout(STEP_TIMEOUT, self.line())
            .await
            .map_err(|_| MailError::Network("the server did not answer in time".into()))??;
        let line = String::from_utf8_lossy(&line).into_owned();
        if let Some(text) = line.strip_prefix("+OK") {
            return Ok(text.trim().to_owned());
        }
        if line.starts_with('+') {
            return Ok(line);
        }
        let Some(text) = line.strip_prefix("-ERR") else {
            return Err(MailError::Protocol("this does not look like a POP3 server".into()));
        };
        let text = text.trim().to_owned();
        Err(
            if text.contains("[IN-USE]")
                || text.contains("[SYS/TEMP]")
                || text.contains("[LOGIN-DELAY]")
            {
                MailError::Busy(text)
            } else if text.contains("[AUTH]") {
                MailError::Auth(text)
            } else {
                MailError::Refused(text)
            },
        )
    }

    async fn command(&mut self, command: &str) -> Result<String> {
        if command.contains(['\r', '\n']) {
            return Err(MailError::Refused("a line break is not allowed here".into()));
        }
        self.stream.get_mut().write_all(format!("{command}\r\n").as_bytes()).await?;
        self.stream.get_mut().flush().await?;
        self.reply().await
    }

    /// Reads up to the terminating dot and undoes dot-stuffing.
    async fn multiline(&mut self) -> Result<Vec<u8>> {
        let read = async {
            let mut content = Vec::new();
            loop {
                let line = self.line().await?;
                if line == b"." {
                    return Ok(content);
                }
                content.extend_from_slice(line.strip_prefix(b".").unwrap_or(&line));
                content.extend_from_slice(b"\r\n");
                if content.len() > MAX_MESSAGE {
                    return Err(MailError::Refused("the message is too large".into()));
                }
            }
        };
        timeout(DOWNLOAD_TIMEOUT, read)
            .await
            .map_err(|_| MailError::Network("the download timed out".into()))?
    }
}

impl Pop3Session {
    pub async fn connect(
        tls: &Tls,
        endpoint: &Endpoint,
        credentials: &Credentials,
    ) -> Result<Self> {
        let mut connection = match endpoint.security {
            Security::Tls | Security::None => {
                let stream = match endpoint.security {
                    Security::None => MailStream::Plain(tls.tcp(endpoint).await?),
                    _ => tls.connect(endpoint).await?,
                };
                let mut connection = Connection::new(stream);
                connection.reply().await?;
                connection
            }
            Security::StartTls => {
                let mut plain = Connection::new(tls.tcp(endpoint).await?);
                plain.reply().await?;
                plain.command("STLS").await.map_err(|_| {
                    MailError::Unsupported("encrypted connections on this port".into())
                })?;
                // Data sent before encryption started could come from anyone.
                if !plain.stream.buffer().is_empty() {
                    return Err(MailError::Protocol("unexpected data before encryption".into()));
                }
                Connection::new(tls.upgrade(&endpoint.host, plain.stream.into_inner()).await?)
            }
        };
        let rejected = |error| match error {
            MailError::Refused(text) => MailError::Auth(text),
            other => other,
        };
        match credentials {
            Credentials::Password { username, password } => {
                connection.command(&format!("USER {username}")).await.map_err(rejected)?;
                connection
                    .command(&format!("PASS {}", password.expose()))
                    .await
                    .map_err(rejected)?;
            }
            Credentials::OAuth { username, access_token } => {
                let message =
                    STANDARD.encode(Credentials::xoauth2(username, access_token).as_bytes());
                let mut reply = connection.command("AUTH XOAUTH2").await.map_err(rejected)?;
                if reply.starts_with('+') {
                    reply = connection.command(&message).await.map_err(rejected)?;
                }
                if reply.starts_with('+') {
                    // Details of the rejection. An empty line makes the server finish.
                    connection.command("").await.map_err(rejected)?;
                    return Err(MailError::Auth("the sign-in was rejected".into()));
                }
            }
        }
        Ok(Self { connection })
    }

    /// Every message on the server, in the order it arrived.
    pub async fn list(&mut self) -> Result<Vec<Listed>> {
        self.connection.command("UIDL").await.map_err(|error| match error {
            MailError::Refused(_) => {
                MailError::Unsupported("permanent message identifiers (UIDL)".into())
            }
            other => other,
        })?;
        let listing = self.connection.multiline().await?;
        let listing = String::from_utf8_lossy(&listing);
        Ok(listing
            .lines()
            .filter_map(|line| {
                let (number, uidl) = line.trim().split_once(' ')?;
                Some(Listed { number: number.parse().ok()?, uidl: uidl.trim().to_owned() })
            })
            .collect())
    }

    pub async fn download(&mut self, message: &Listed) -> Result<Vec<u8>> {
        self.connection.command(&format!("RETR {}", message.number)).await?;
        self.connection.multiline().await
    }

    /// Marks a message for deletion. It happens when the session is closed properly.
    pub async fn delete(&mut self, message: &Listed) -> Result<()> {
        self.connection.command(&format!("DELE {}", message.number)).await.map(drop)
    }

    pub async fn close(mut self) -> Result<()> {
        self.connection.command("QUIT").await.map(drop)
    }
}
