//! # velora-protocol-smtp
//!
//! **Responsibility:** the SMTP submission adapter.
//!
//! The conversation is driven step by step rather than in one call, because it matters whether a
//! failure happened before or after the content was handed over.

mod stream;

use std::{net::Ipv4Addr, time::Duration};

use lettre::{
    Address,
    transport::smtp::{
        Error,
        authentication::{Credentials as SmtpCredentials, Mechanism},
        client::{AsyncSmtpConnection, AsyncTokioStream, Certificate, TlsParameters},
        commands::{Data, Mail, Rcpt},
        extension::{ClientId, Extension, MailBodyParameter, MailParameter},
    },
};
use tokio::time::timeout;
use velora_domain::{Endpoint, Security};
use velora_protocol_core::{CONNECT_TIMEOUT, Credentials, MailError, Result, SendError, Tls};

use crate::stream::Connected;

const STEP_TIMEOUT: Duration = Duration::from_secs(60);
const CONTENT_TIMEOUT: Duration = Duration::from_secs(600);

pub struct SmtpSession {
    connection: AsyncSmtpConnection,
}

/// Every reply from the server as a sentence, or a description of what went wrong.
fn mail_error(error: &Error) -> MailError {
    let text = {
        use std::error::Error as _;
        error.source().map_or_else(|| error.to_string(), ToString::to_string)
    };
    if error.is_permanent() {
        match error.status().map(u16::from) {
            Some(530 | 534 | 535 | 538) => MailError::Auth(text),
            _ => MailError::Refused(text),
        }
    } else if error.is_transient() {
        MailError::Busy(text)
    } else if text.to_lowercase().contains("certificate") {
        MailError::Certificate(text)
    } else if error.is_client() {
        MailError::Unsupported(text)
    } else {
        MailError::Network(text)
    }
}

async fn step<T>(limit: Duration, work: impl Future<Output = Result<T, Error>>) -> Result<T> {
    match timeout(limit, work).await {
        Ok(result) => result.map_err(|error| mail_error(&error)),
        Err(_) => Err(MailError::Network("the server did not answer in time".into())),
    }
}

impl SmtpSession {
    /// Connects and, with credentials, signs in.
    pub async fn connect(
        tls: &Tls,
        endpoint: &Endpoint,
        credentials: Option<&Credentials>,
    ) -> Result<Self> {
        // The name of this computer is nobody's business.
        let hello = ClientId::Ipv4(Ipv4Addr::LOCALHOST);

        let stream: Box<dyn AsyncTokioStream> = match endpoint.security {
            Security::Tls => Box::new(Connected(tls.connect(endpoint).await?)),
            Security::StartTls | Security::None => Box::new(tls.tcp(endpoint).await?),
        };
        let connect = AsyncSmtpConnection::connect_with_transport(stream, &hello);
        let mut connection = step(CONNECT_TIMEOUT, connect).await?;
        if endpoint.security == Security::StartTls {
            if !connection.can_starttls() {
                return Err(MailError::Unsupported("encrypted connections on this port".into()));
            }
            let mut parameters = TlsParameters::builder(endpoint.host.clone());
            for root in tls.extra_roots() {
                let root =
                    Certificate::from_der(root.to_vec()).map_err(|error| mail_error(&error))?;
                parameters = parameters.add_root_certificate(root);
            }
            let parameters = parameters.build().map_err(|error| mail_error(&error))?;
            step(CONNECT_TIMEOUT, connection.starttls(parameters, &hello)).await?;
        }

        // Some old relays know their users by network address and offer no sign-in.
        let Some(credentials) = credentials else { return Ok(Self { connection }) };
        let (mechanisms, login): (&[Mechanism], _) = match credentials {
            Credentials::Password { username, password } => (
                &[Mechanism::Plain, Mechanism::Login],
                SmtpCredentials::new(username.clone(), password.expose().to_owned()),
            ),
            Credentials::OAuth { username, access_token } => (
                &[Mechanism::Xoauth2],
                SmtpCredentials::new(username.clone(), access_token.expose().to_owned()),
            ),
        };
        step(STEP_TIMEOUT, connection.auth(mechanisms, &login)).await.map_err(
            |error| match error {
                MailError::Refused(text) => MailError::Auth(text),
                other => other,
            },
        )?;
        Ok(Self { connection })
    }

    /// Sends a finished message. If any recipient is refused, nobody receives it.
    pub async fn send(
        &mut self,
        from: &str,
        recipients: &[String],
        raw: &[u8],
    ) -> Result<(), SendError> {
        let address = |text: &str| {
            text.parse::<Address>()
                .map_err(|_| MailError::Refused(format!("“{text}” is not a valid address")))
        };
        let server = self.connection.server_info();
        let mut parameters = Vec::new();
        if !from.is_ascii() || recipients.iter().any(|recipient| !recipient.is_ascii()) {
            if !server.supports_feature(Extension::SmtpUtfEight) {
                return Err(MailError::Unsupported(
                    "addresses with international characters".into(),
                )
                .into());
            }
            parameters.push(MailParameter::SmtpUtfEight);
        }
        if !raw.is_ascii() {
            if !server.supports_feature(Extension::EightBitMime) {
                return Err(MailError::Unsupported("messages with 8-bit content".into()).into());
            }
            parameters.push(MailParameter::Body(MailBodyParameter::EightBitMime));
        }

        step(STEP_TIMEOUT, self.connection.command(Mail::new(Some(address(from)?), parameters)))
            .await?;
        for recipient in recipients {
            step(STEP_TIMEOUT, self.connection.command(Rcpt::new(address(recipient)?, Vec::new())))
                .await
                .map_err(|error| match error {
                    MailError::Refused(text) => MailError::Refused(format!("{recipient}: {text}")),
                    other => other,
                })?;
        }
        let reply = step(STEP_TIMEOUT, self.connection.command(Data)).await?;
        if !reply.has_code(354) {
            return Err(MailError::Protocol("the server did not ask for the message".into()).into());
        }

        // From here on, silence means that the message may have been accepted.
        match timeout(CONTENT_TIMEOUT, self.connection.message(raw)).await {
            Ok(Ok(reply)) if reply.is_positive() => Ok(()),
            Ok(Err(error)) if error.is_permanent() || error.is_transient() => {
                Err(mail_error(&error).into())
            }
            _ => Err(SendError::Uncertain),
        }
    }

    pub async fn close(&mut self) {
        let _ = timeout(Duration::from_secs(2), self.connection.quit()).await;
    }
}
