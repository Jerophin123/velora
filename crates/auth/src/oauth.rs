//! OAuth 2.0 for installed applications: authorization code with PKCE in the system browser and a
//! loopback redirect (RFC 6749, 7636 and 8252).

use std::{collections::HashMap, path::Path, time::Duration};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    time::timeout,
};
use url::Url;
use velora_domain::Provider;
use velora_protocol_core::{MailError, Secret, Tls};

const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(600);

#[derive(Debug, thiserror::Error)]
pub enum OAuthError {
    #[error("The sign-in was cancelled.")]
    Cancelled,
    #[error("The sign-in took too long. Please try again.")]
    TimedOut,
    #[error("The provider refused the sign-in: {0}")]
    Refused(String),
    #[error("The answer from the browser did not belong to this sign-in.")]
    StateMismatch,
    #[error(transparent)]
    Connection(#[from] MailError),
}

/// How this application is registered with a provider, and where the provider's pages are.
#[derive(Debug, Clone)]
pub struct OAuthClient {
    pub client_id: String,
    /// Google issues one to desktop applications too, but does not treat it as confidential.
    pub client_secret: Option<Secret>,
    pub authorize_url: String,
    pub token_url: String,
    pub scopes: String,
    /// The host of the loopback redirect. Google accepts any loopback address; Microsoft only matches
    /// a registered `http://localhost`, whatever the port.
    pub redirect_host: RedirectHost,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RedirectHost {
    /// `127.0.0.1`, as RFC 8252 recommends.
    #[default]
    Ip,
    /// `localhost`. Browsers may resolve it to `::1` or to `127.0.0.1`, so both are listened on.
    Localhost,
}

#[derive(Debug, Default, Clone)]
pub struct OAuthClients(HashMap<Provider, OAuthClient>);

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Registration {
    client_id: String,
    client_secret: Option<String>,
}

impl OAuthClients {
    /// Reads registrations from the build and from `oauth-clients.json`, which wins. Without one, a
    /// provider's sign-in is not offered.
    pub fn load(directory: &Path) -> Self {
        let mut clients = Self::default();
        let built_in = [
            (
                Provider::Google,
                option_env!("VELORA_GOOGLE_CLIENT_ID"),
                option_env!("VELORA_GOOGLE_CLIENT_SECRET"),
            ),
            (Provider::Microsoft, option_env!("VELORA_MICROSOFT_CLIENT_ID"), None),
        ];
        for (provider, id, secret) in built_in {
            if let Some(id) = id.filter(|id| !id.is_empty()) {
                clients.register(
                    provider,
                    id.to_owned(),
                    secret.map(|s| Secret::new(s.to_owned())),
                );
            }
        }
        match std::fs::read(directory.join("oauth-clients.json")) {
            Ok(file) => match serde_json::from_slice::<HashMap<Provider, Registration>>(&file) {
                Ok(registrations) => {
                    for (provider, registration) in registrations {
                        clients.register(
                            provider,
                            registration.client_id,
                            registration.client_secret.map(Secret::new),
                        );
                    }
                }
                Err(error) => {
                    tracing::error!(
                        line = error.line(),
                        "oauth-clients.json is not valid and was ignored"
                    );
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => tracing::error!(%error, "could not read oauth-clients.json"),
        }
        clients
    }

    fn register(&mut self, provider: Provider, client_id: String, client_secret: Option<Secret>) {
        let (authorize_url, token_url, scopes, redirect_host) = match provider {
            Provider::Google => (
                "https://accounts.google.com/o/oauth2/v2/auth",
                "https://oauth2.googleapis.com/token",
                "https://mail.google.com/",
                RedirectHost::Ip,
            ),
            Provider::Microsoft => (
                "https://login.microsoftonline.com/common/oauth2/v2.0/authorize",
                "https://login.microsoftonline.com/common/oauth2/v2.0/token",
                "https://outlook.office.com/IMAP.AccessAsUser.All https://outlook.office.com/SMTP.Send offline_access",
                RedirectHost::Localhost,
            ),
            // The others offer no public registration for mail.
            _ => return,
        };
        self.insert(
            provider,
            OAuthClient {
                client_id,
                client_secret,
                authorize_url: authorize_url.into(),
                token_url: token_url.into(),
                scopes: scopes.into(),
                redirect_host,
            },
        );
    }

    pub fn insert(&mut self, provider: Provider, client: OAuthClient) {
        self.0.insert(provider, client);
    }

    pub fn get(&self, provider: Provider) -> Option<&OAuthClient> {
        self.0.get(&provider)
    }
}

/// Tokens from a provider. `Debug` does not show them.
#[derive(Debug, Clone)]
pub struct TokenSet {
    pub access: Secret,
    pub refresh: Option<Secret>,
    /// Seconds.
    pub expires_in: u64,
}

/// A sign-in that is waiting for the browser.
pub struct OAuthFlow {
    client: OAuthClient,
    /// One, or two when the redirect names `localhost`: `127.0.0.1` first, then `::1`.
    listeners: Vec<TcpListener>,
    redirect: String,
    verifier: Secret,
    state: String,
    /// Open this in the system browser.
    pub url: String,
}

fn random() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}

impl OAuthFlow {
    pub async fn start(client: &OAuthClient, login_hint: &str) -> Result<Self, OAuthError> {
        let listener = TcpListener::bind("127.0.0.1:0").await.map_err(MailError::from)?;
        let port = listener.local_addr().map_err(MailError::from)?.port();
        let mut listeners = vec![listener];
        let redirect = match client.redirect_host {
            RedirectHost::Ip => format!("http://127.0.0.1:{port}/"),
            RedirectHost::Localhost => {
                // A computer without IPv6, or with the port taken there, still has the first one.
                if let Ok(second) = TcpListener::bind(("::1", port)).await {
                    listeners.push(second);
                }
                format!("http://localhost:{port}/")
            }
        };
        let (verifier, state) = (random(), random());
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(&verifier));
        let mut url = Url::parse(&client.authorize_url)
            .map_err(|_| MailError::Protocol("the sign-in address is not valid".into()))?;
        url.query_pairs_mut()
            .append_pair("client_id", &client.client_id)
            .append_pair("response_type", "code")
            .append_pair("redirect_uri", &redirect)
            .append_pair("scope", &client.scopes)
            .append_pair("code_challenge", &challenge)
            .append_pair("code_challenge_method", "S256")
            .append_pair("state", &state)
            // Google only sends a refresh token when asked like this.
            .append_pair("access_type", "offline")
            .append_pair("prompt", "consent");
        if !login_hint.is_empty() {
            url.query_pairs_mut().append_pair("login_hint", login_hint);
        }
        Ok(Self {
            client: client.clone(),
            listeners,
            redirect,
            verifier: Secret::new(verifier),
            state,
            url: url.into(),
        })
    }

    /// Waits for the browser to return and exchanges the code for tokens.
    pub async fn finish(self, tls: &Tls) -> Result<TokenSet, OAuthError> {
        let code =
            timeout(SIGN_IN_TIMEOUT, self.code()).await.map_err(|_| OAuthError::TimedOut)??;
        let mut form = vec![
            ("grant_type", "authorization_code"),
            ("code", code.expose()),
            ("redirect_uri", &self.redirect),
            ("client_id", &self.client.client_id),
            ("code_verifier", self.verifier.expose()),
        ];
        if let Some(secret) = &self.client.client_secret {
            form.push(("client_secret", secret.expose()));
        }
        Ok(request_tokens(tls, &self.client.token_url, &form).await?)
    }

    async fn accept(&self) -> std::io::Result<(tokio::net::TcpStream, std::net::SocketAddr)> {
        match self.listeners.as_slice() {
            [first, second, ..] => tokio::select! {
                accepted = first.accept() => accepted,
                accepted = second.accept() => accepted,
            },
            [only] => only.accept().await,
            [] => unreachable!("start always binds one listener"),
        }
    }

    async fn code(&self) -> Result<Secret, OAuthError> {
        loop {
            let (mut stream, _) = self.accept().await.map_err(MailError::from)?;
            // One line is enough. Other programs on this computer can connect too, so nothing here
            // may block or fail the sign-in.
            let mut request = vec![0; 8192];
            let mut length = 0;
            let read = async {
                while length < request.len() && !request[..length].contains(&b'\n') {
                    match stream.read(&mut request[length..]).await {
                        Ok(read) if read > 0 => length += read,
                        _ => break,
                    }
                }
            };
            let _ = timeout(Duration::from_secs(5), read).await;
            let line = String::from_utf8_lossy(&request[..length]).into_owned();
            let target = line
                .strip_prefix("GET ")
                .and_then(|rest| rest.split(' ').next())
                .unwrap_or_default();
            let Ok(url) = Url::parse(&self.redirect).and_then(|base| base.join(target)) else {
                continue;
            };
            let query: HashMap<_, _> = url.query_pairs().into_owned().collect();

            // Browsers also ask for an icon. Only a request that answers this sign-in counts.
            let outcome = if !query.contains_key("code") && !query.contains_key("error") {
                None
            } else if query.get("state") != Some(&self.state) {
                Some(Err(OAuthError::StateMismatch))
            } else if let Some(error) = query.get("error") {
                Some(Err(match error.as_str() {
                    "access_denied" => OAuthError::Cancelled,
                    other => OAuthError::Refused(
                        query.get("error_description").unwrap_or(&other.to_owned()).clone(),
                    ),
                }))
            } else {
                query.get("code").map(|code| Ok(Secret::new(code.clone())))
            };
            let (status, text) = match &outcome {
                None => ("404 Not Found", ""),
                Some(Ok(_)) => {
                    ("200 OK", "You are signed in. You can close this page and return to VELORA.")
                }
                Some(Err(_)) => {
                    ("200 OK", "The sign-in did not finish. Return to VELORA to try again.")
                }
            };
            let page = format!(
                "<!doctype html><meta charset=utf-8><title>VELORA</title><body style=\"font:16px system-ui;\
                 display:grid;place-items:center;height:90vh;color-scheme:light dark\"><p>{text}</p>"
            );
            let answer = format!(
                "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
                 Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n{page}",
                page.len()
            );
            let _ = timeout(Duration::from_secs(5), stream.write_all(answer.as_bytes())).await;
            let _ = stream.shutdown().await;
            match outcome {
                None => {}
                // Not ours: perhaps an old tab, perhaps an attack. Keep waiting for the real one.
                Some(Err(OAuthError::StateMismatch)) => {
                    tracing::warn!("ignored a foreign sign-in answer")
                }
                Some(result) => return result,
            }
        }
    }
}

#[derive(Deserialize)]
struct TokenAnswer {
    access_token: String,
    refresh_token: Option<String>,
    #[serde(default)]
    expires_in: u64,
}

#[derive(Deserialize)]
struct TokenRefusal {
    error: String,
}

async fn request_tokens(
    tls: &Tls,
    url: &str,
    form: &[(&str, &str)],
) -> Result<TokenSet, MailError> {
    let network = |error: reqwest::Error| MailError::Network(error.without_url().to_string());
    let response = tls.http()?.post(url).form(form).send().await.map_err(network)?;
    let status = response.status();
    let body = response.bytes().await.map_err(network)?;
    if status.is_success() {
        let answer: TokenAnswer = serde_json::from_slice(&body)
            .map_err(|_| MailError::Protocol("the sign-in answer could not be read".into()))?;
        return Ok(TokenSet {
            access: Secret::new(answer.access_token),
            refresh: answer.refresh_token.map(Secret::new),
            expires_in: if answer.expires_in == 0 { 3600 } else { answer.expires_in },
        });
    }
    if status.is_server_error() || status.as_u16() == 429 {
        return Err(MailError::Busy(status.to_string()));
    }
    // Only the standard error code is passed on: the rest of the answer may be sensitive.
    let reason = serde_json::from_slice::<TokenRefusal>(&body).map(|refusal| refusal.error);
    Err(MailError::Auth(match reason.as_deref() {
        Ok("invalid_grant") => "the sign-in has expired or was withdrawn".into(),
        Ok(other) => other.to_owned(),
        Err(_) => status.to_string(),
    }))
}

/// Gets a new access token.
pub async fn refresh(
    tls: &Tls,
    client: &OAuthClient,
    refresh_token: &Secret,
) -> Result<TokenSet, MailError> {
    let mut form = vec![
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token.expose()),
        ("client_id", &client.client_id),
    ];
    if let Some(secret) = &client.client_secret {
        form.push(("client_secret", secret.expose()));
    }
    request_tokens(tls, &client.token_url, &form).await
}
