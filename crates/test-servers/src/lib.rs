//! # velora-test-servers
//!
//! **Responsibility:** small IMAP, SMTP, POP3 and JMAP servers for tests. They speak the real
//! protocols over real TLS connections and share one mailbox store. Written from the standards,
//! independently of the client code. Never part of the application.

mod imap;
mod jmap;
mod pop3;
mod smtp;
mod store;

use std::sync::{Arc, Mutex, MutexGuard};

use rcgen::{
    BasicConstraints, CertificateParams, CertifiedIssuer, ExtendedKeyUsagePurpose, IsCa, KeyPair,
    KeyUsagePurpose,
};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::TcpListener,
    sync::Notify,
};
use tokio_rustls::TlsAcceptor;

pub use store::{Folder, Message, Sent, Store};

pub const USER: &str = "ann@localhost";
pub const PASSWORD: &str = "correct horse";
pub const TOKEN: &str = "token-1";

pub trait Stream: AsyncRead + AsyncWrite + Unpin + Send {}
impl<T: AsyncRead + AsyncWrite + Unpin + Send> Stream for T {}

#[derive(Clone)]
pub(crate) struct Shared {
    pub store: Arc<Mutex<Store>>,
    /// Wakes connections that wait for news.
    pub changed: Arc<Notify>,
    pub tls: TlsAcceptor,
}

impl Shared {
    pub fn store(&self) -> MutexGuard<'_, Store> {
        self.store.lock().unwrap()
    }

    /// Whether this moment should break the connection.
    pub fn fault(&self, at: &str) -> bool {
        let mut store = self.store();
        match store.faults.iter().position(|fault| at.contains(fault.as_str())) {
            Some(index) => {
                store.faults.remove(index);
                true
            }
            None => false,
        }
    }
}

pub struct TestServer {
    shared: Shared,
    root: CertificateDer<'static>,
    root_pem: String,
    pub imap: u16,
    pub imap_starttls: u16,
    pub smtp: u16,
    pub smtp_starttls: u16,
    pub pop3: u16,
    pub pop3_starttls: u16,
    pub jmap: u16,
}

impl TestServer {
    pub async fn start() -> Self {
        Self::start_with(Store::default()).await
    }

    pub async fn start_with(store: Store) -> Self {
        let mut params = CertificateParams::new(Vec::new()).unwrap();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        params.key_usages = vec![KeyUsagePurpose::KeyCertSign, KeyUsagePurpose::CrlSign];
        params.distinguished_name.push(rcgen::DnType::CommonName, "VELORA test authority");
        let ca = CertifiedIssuer::self_signed(params, KeyPair::generate().unwrap()).unwrap();
        let key = KeyPair::generate().unwrap();
        let mut params = CertificateParams::new(vec!["localhost".into()]).unwrap();
        params.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
        params.use_authority_key_identifier_extension = true;
        let leaf = params.signed_by(&key, &ca).unwrap();
        let root: CertificateDer<'static> = ca.der().clone();
        let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(key.serialize_der()));
        #[expect(deprecated, reason = "the same provider as the application")]
        let provider = rustls::crypto::ring::default_provider();
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![leaf.der().clone(), root.clone()], key)
            .unwrap();
        let shared = Shared {
            store: Arc::new(Mutex::new(store)),
            changed: Arc::new(Notify::new()),
            tls: TlsAcceptor::from(Arc::new(config)),
        };

        macro_rules! listen {
            ($serve:path, $implicit:expr) => {{
                let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
                let port = listener.local_addr().unwrap().port();
                let shared = shared.clone();
                tokio::spawn(async move {
                    while let Ok((socket, _)) = listener.accept().await {
                        let shared = shared.clone();
                        tokio::spawn(async move {
                            if shared.store().offline {
                                return;
                            }
                            // Connection errors are the client's business.
                            let _ = if $implicit {
                                match shared.tls.clone().accept(socket).await {
                                    Ok(stream) => $serve(Box::new(stream), shared, None).await,
                                    Err(_) => Ok(()),
                                }
                            } else {
                                $serve(Box::new(socket), shared, Some(())).await
                            };
                        });
                    }
                });
                port
            }};
        }
        let imap = listen!(imap::serve, true);
        let smtp = listen!(smtp::serve, true);
        let pop3 = listen!(pop3::serve, true);
        let jmap = listen!(jmap::serve, true);
        let imap_starttls = listen!(imap::serve, false);
        let smtp_starttls = listen!(smtp::serve, false);
        let pop3_starttls = listen!(pop3::serve, false);
        Self {
            shared,
            root,
            root_pem: ca.pem(),
            imap,
            imap_starttls,
            smtp,
            smtp_starttls,
            pop3,
            pop3_starttls,
            jmap,
        }
    }

    /// The authority that clients have to trust.
    pub fn root(&self) -> CertificateDer<'static> {
        self.root.clone()
    }

    pub fn root_pem(&self) -> &str {
        &self.root_pem
    }

    pub fn store(&self) -> MutexGuard<'_, Store> {
        self.shared.store()
    }

    /// Puts a message into a mailbox and tells waiting clients.
    pub fn deliver(&self, mailbox: &str, raw: &str) -> u32 {
        let uid = self.store().add(mailbox, raw.as_bytes().to_vec(), &[]);
        self.notify();
        uid
    }

    pub fn notify(&self) {
        self.shared.changed.notify_waiters();
    }

    /// Breaks the connection when a client next does something containing this text.
    pub fn break_at(&self, at: &str) {
        self.store().faults.push(at.to_owned());
    }
}

pub const MONTHS: [&str; 12] =
    ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Year, month, day, hour, minute and second in UTC, of a time in seconds since 1970.
pub fn calendar(seconds: u64) -> (u64, usize, u64, u64, u64, u64) {
    let leap =
        |year: u64| year.is_multiple_of(4) && !year.is_multiple_of(100) || year.is_multiple_of(400);
    let (mut days, mut year, mut month) = (seconds / 86_400, 1970, 0);
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let lengths = [31, 28 + u64::from(leap(year)), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    while days >= lengths[month] {
        days -= lengths[month];
        month += 1;
    }
    (year, month + 1, days + 1, seconds / 3600 % 24, seconds / 60 % 60, seconds % 60)
}

/// A simple message for tests.
pub fn mail(from: &str, subject: &str, body: &str) -> String {
    let id = subject.to_lowercase().replace(|c: char| !c.is_ascii_alphanumeric(), "-");
    format!(
        "From: {from}\r\nTo: {USER}\r\nSubject: {subject}\r\nMessage-ID: <{id}@test>\r\n\
         Date: Sun, 1 Mar 2026 09:00:00 +0000\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n"
    )
}
