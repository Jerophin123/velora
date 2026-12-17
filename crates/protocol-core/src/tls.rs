use std::{io, net::SocketAddr, sync::Arc, time::Duration};

use rustls::{
    ClientConfig,
    crypto::CryptoProvider,
    pki_types::{CertificateDer, ServerName},
};
use rustls_platform_verifier::Verifier;
use tokio::{
    net::{TcpStream, lookup_host},
    task::JoinSet,
    time::{sleep, timeout},
};
use tokio_rustls::{TlsConnector, client::TlsStream};
use velora_domain::Endpoint;

use crate::{MailError, MailStream, Result};

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);

/// How long an address may stay silent before the next one is tried as well.
const HEAD_START: Duration = Duration::from_millis(250);

/// Connects to whichever address answers first (RFC 8305), so that a computer with a broken IPv6
/// connection does not wait for it.
async fn race(addresses: Vec<SocketAddr>) -> io::Result<TcpStream> {
    // Alternate between the families, beginning with the one the system prefers.
    let preferred = addresses.first().map(SocketAddr::is_ipv6);
    let (first, second): (Vec<_>, Vec<_>) =
        addresses.into_iter().partition(|address| Some(address.is_ipv6()) == preferred);
    let mut ordered = Vec::with_capacity(first.len() + second.len());
    let (mut first, mut second) = (first.into_iter(), second.into_iter());
    loop {
        let pair = [first.next(), second.next()];
        if pair.iter().all(Option::is_none) {
            break;
        }
        ordered.extend(pair.into_iter().flatten());
    }

    let mut waiting = ordered.into_iter();
    let mut attempts = JoinSet::new();
    let mut failure = io::Error::new(io::ErrorKind::NotFound, "the server name has no address");
    loop {
        if let Some(address) = waiting.next() {
            attempts.spawn(TcpStream::connect(address));
        } else if attempts.is_empty() {
            return Err(failure);
        }
        let more = waiting.len() > 0;
        tokio::select! {
            Some(finished) = attempts.join_next() => match finished {
                // Dropping the set abandons the other attempts.
                Ok(Ok(stream)) => return Ok(stream),
                Ok(Err(error)) => failure = error,
                Err(error) => failure = io::Error::other(error),
            },
            () = sleep(HEAD_START), if more => {}
        }
    }
}

/// Makes encrypted connections. Certificates are checked the way the operating system does, and
/// there is no way to turn that off.
#[derive(Debug, Clone)]
pub struct Tls {
    config: Arc<ClientConfig>,
    extra_roots: Vec<CertificateDer<'static>>,
}

impl Tls {
    pub fn new() -> Result<Self> {
        Self::with_extra_roots(Vec::new())
    }

    /// Also trusts these authorities. Used by tests that run their own servers.
    pub fn with_extra_roots(extra_roots: Vec<CertificateDer<'static>>) -> Result<Self> {
        let failed = |error: rustls::Error| MailError::Certificate(error.to_string());
        #[expect(
            deprecated,
            reason = "ring needs no C toolchain; see docs/security/threat-model.md"
        )]
        let provider: Arc<CryptoProvider> = Arc::new(rustls::crypto::ring::default_provider());
        let verifier = if extra_roots.is_empty() {
            Verifier::new(provider.clone())
        } else {
            Verifier::new_with_extra_roots(extra_roots.iter().cloned(), provider.clone())
        }
        .map_err(failed)?;
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .map_err(failed)?
            .dangerous() // The name rustls gives to any verifier other than its own.
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth();
        Ok(Self { config: Arc::new(config), extra_roots })
    }

    pub fn config(&self) -> &ClientConfig {
        &self.config
    }

    pub fn extra_roots(&self) -> &[CertificateDer<'static>] {
        &self.extra_roots
    }

    /// An HTTP client that only speaks HTTPS.
    pub fn http(&self) -> Result<reqwest::Client> {
        let mut config = (*self.config).clone();
        config.alpn_protocols = vec![b"h2".to_vec(), b"http/1.1".to_vec()];
        reqwest::Client::builder()
            .tls_backend_preconfigured(config)
            .https_only(true)
            .connect_timeout(CONNECT_TIMEOUT)
            .read_timeout(Duration::from_secs(90))
            .user_agent("VELORA")
            .build()
            .map_err(|error| MailError::Network(error.to_string()))
    }

    /// Opens a connection. With STARTTLS it is not encrypted yet: the caller must call
    /// [`Tls::upgrade`] before using it.
    pub async fn tcp(&self, endpoint: &Endpoint) -> Result<TcpStream> {
        let connect = async {
            race(lookup_host((endpoint.host.as_str(), endpoint.port)).await?.collect()).await
        };
        let stream = timeout(CONNECT_TIMEOUT, connect)
            .await
            .map_err(|_| MailError::Network("the connection timed out".into()))??;
        stream.set_nodelay(true)?;
        Ok(stream)
    }

    pub async fn upgrade(&self, host: &str, stream: TcpStream) -> Result<MailStream> {
        let name = ServerName::try_from(host.to_owned())
            .map_err(|_| MailError::Certificate(format!("“{host}” is not a valid server name")))?;
        let handshake = TlsConnector::from(self.config.clone()).connect(name, stream);
        let stream: TlsStream<TcpStream> = timeout(CONNECT_TIMEOUT, handshake)
            .await
            .map_err(|_| MailError::Network("the secure connection timed out".into()))??;
        Ok(MailStream::Encrypted(Box::new(stream)))
    }

    pub async fn connect(&self, endpoint: &Endpoint) -> Result<MailStream> {
        let stream = self.tcp(endpoint).await?;
        self.upgrade(&endpoint.host, stream).await
    }
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use tokio::net::TcpListener;

    use super::*;

    #[tokio::test]
    async fn a_dead_address_does_not_hold_up_a_working_one() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let alive = listener.local_addr().unwrap();
        // Reserved for documentation (RFC 5737 and RFC 3849), so nothing answers.
        let dead = ["[2001:db8::1]:993", "192.0.2.1:993"].map(|address| address.parse().unwrap());
        let start = Instant::now();
        let stream = race(vec![dead[0], dead[1], alive]).await.unwrap();
        assert_eq!(stream.peer_addr().unwrap(), alive);
        assert!(start.elapsed() < Duration::from_secs(2), "{:?}", start.elapsed());
    }

    #[tokio::test]
    async fn reports_why_no_address_works() {
        assert_eq!(race(Vec::new()).await.unwrap_err().kind(), io::ErrorKind::NotFound);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let closed = listener.local_addr().unwrap();
        drop(listener);
        assert_eq!(race(vec![closed]).await.unwrap_err().kind(), io::ErrorKind::ConnectionRefused);
    }
}
