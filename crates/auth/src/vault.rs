use std::{
    collections::HashMap,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use velora_domain::{
    Account, AccountConfig, AccountId, AuthMethod, OutgoingSignIn, Protocol, Provider,
};
use velora_protocol_core::{Credentials, MailError, Secret, Tls};

use crate::{OAuthClients, TokenSet, oauth};

#[derive(Debug, Clone, thiserror::Error)]
#[error("the system’s credential store could not be used: {0}")]
pub struct CredentialStoreError(pub String);

/// Where the operating system keeps secrets. Calls may block.
pub trait CredentialStore: Send + Sync + 'static {
    fn get(&self, key: &str) -> Result<Option<Secret>, CredentialStoreError>;
    fn set(&self, key: &str, secret: &Secret) -> Result<(), CredentialStoreError>;
    /// Deleting something that does not exist succeeds.
    fn delete(&self, key: &str) -> Result<(), CredentialStoreError>;
}

/// Keeps secrets in memory only. For tests.
#[derive(Default)]
pub struct MemoryStore(Mutex<HashMap<String, Secret>>);

impl CredentialStore for MemoryStore {
    fn get(&self, key: &str) -> Result<Option<Secret>, CredentialStoreError> {
        Ok(self.0.lock().unwrap_or_else(PoisonError::into_inner).get(key).cloned())
    }
    fn set(&self, key: &str, secret: &Secret) -> Result<(), CredentialStoreError> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.to_owned(), secret.clone());
        Ok(())
    }
    fn delete(&self, key: &str) -> Result<(), CredentialStoreError> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).remove(key);
        Ok(())
    }
}

struct AccessToken {
    secret: Secret,
    expires: Instant,
}

/// Hands out credentials. Passwords and refresh tokens live in the system's credential store;
/// access tokens only in memory.
#[derive(Clone)]
pub struct Vault {
    store: Arc<dyn CredentialStore>,
    tls: Tls,
    clients: Arc<OAuthClients>,
    access: Arc<tokio::sync::Mutex<HashMap<AccountId, AccessToken>>>,
}

impl From<CredentialStoreError> for MailError {
    fn from(error: CredentialStoreError) -> Self {
        Self::Auth(error.to_string())
    }
}

fn key(account: &AccountId) -> String {
    format!("account/{account}")
}

fn outgoing_key(account: &AccountId) -> String {
    format!("account/{account}/outgoing")
}

impl Vault {
    pub fn new(store: Arc<dyn CredentialStore>, tls: Tls, clients: OAuthClients) -> Self {
        Self { store, tls, clients: Arc::new(clients), access: Arc::default() }
    }

    pub fn clients(&self) -> &OAuthClients {
        &self.clients
    }

    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&dyn CredentialStore) -> Result<T, CredentialStoreError> + Send + 'static,
    ) -> Result<T, CredentialStoreError> {
        let store = self.store.clone();
        tokio::task::spawn_blocking(move || work(&*store))
            .await
            .map_err(|_| CredentialStoreError("it stopped unexpectedly".into()))?
    }

    pub async fn get(&self, key: String) -> Result<Option<Secret>, CredentialStoreError> {
        self.blocking(move |store| store.get(&key)).await
    }

    pub async fn set(&self, key: String, secret: Secret) -> Result<(), CredentialStoreError> {
        self.blocking(move |store| store.set(&key, &secret)).await
    }

    pub async fn delete(&self, key: String) -> Result<(), CredentialStoreError> {
        self.blocking(move |store| store.delete(&key)).await
    }

    /// Stores an account's password, or the refresh token of a completed sign-in.
    pub async fn account_set(
        &self,
        account: &AccountId,
        secret: Secret,
    ) -> Result<(), CredentialStoreError> {
        self.access.lock().await.remove(account);
        self.set(key(account), secret).await
    }

    pub async fn account_forget(&self, account: &AccountId) -> Result<(), CredentialStoreError> {
        self.access.lock().await.remove(account);
        self.outgoing_set(account, None).await?;
        self.delete(key(account)).await
    }

    /// Stores or forgets the outgoing server's own password.
    pub async fn outgoing_set(
        &self,
        account: &AccountId,
        secret: Option<Secret>,
    ) -> Result<(), CredentialStoreError> {
        match secret {
            Some(secret) => self.set(outgoing_key(account), secret).await,
            None => self.delete(outgoing_key(account)).await,
        }
    }

    /// What to sign in to the outgoing server with. `None` if it wants no sign-in.
    pub async fn outgoing_credentials(
        &self,
        account: &Account,
    ) -> Result<Option<Credentials>, MailError> {
        let config = &account.config;
        Ok(match config.outgoing_sign_in {
            OutgoingSignIn::Same => Some(self.credentials(account).await?),
            OutgoingSignIn::None => None,
            OutgoingSignIn::Own => {
                let password = self.get(outgoing_key(&account.id)).await?.ok_or_else(|| {
                    MailError::Auth("no password is stored for the outgoing server".into())
                })?;
                Some(Credentials::Password { username: config.outgoing_username.clone(), password })
            }
        })
    }

    /// Drops a rejected access token, so that the next connection gets a new one.
    pub async fn token_rejected(&self, account: &AccountId) -> bool {
        self.access.lock().await.remove(account).is_some()
    }

    /// Credentials for a connection, renewing the access token when it is about to expire.
    pub async fn credentials(&self, account: &Account) -> Result<Credentials, MailError> {
        let config = &account.config;
        if config.auth == AuthMethod::Password {
            let secret = self.get(key(&account.id)).await?;
            let secret = secret.ok_or_else(|| MailError::Auth("no password is stored".into()))?;
            return Ok(password_credentials(config, secret));
        }
        // Held while renewing, so that parallel connections do not renew at the same time.
        let mut access = self.access.lock().await;
        if let Some(token) = access.get(&account.id)
            && token.expires > Instant::now()
        {
            return Ok(Credentials::OAuth {
                username: config.username.clone(),
                access_token: token.secret.clone(),
            });
        }
        let client = self
            .clients
            .get(config.provider)
            .ok_or_else(|| MailError::Auth("this build has no sign-in for this provider".into()))?;
        let stored = self.get(key(&account.id)).await?;
        let stored = stored.ok_or_else(|| MailError::Auth("you are not signed in".into()))?;
        let tokens = oauth::refresh(&self.tls, client, &stored).await?;
        if let Some(renewed) = tokens.refresh.filter(|renewed| *renewed != stored) {
            self.set(key(&account.id), renewed).await?;
        }
        access.insert(
            account.id.clone(),
            AccessToken {
                secret: tokens.access.clone(),
                expires: Instant::now() + usable(tokens.expires_in),
            },
        );
        Ok(Credentials::OAuth { username: config.username.clone(), access_token: tokens.access })
    }

    /// Keeps the access token of a sign-in that has just finished.
    pub async fn account_signed_in(
        &self,
        account: &AccountId,
        tokens: TokenSet,
    ) -> Result<(), CredentialStoreError> {
        let refresh = tokens
            .refresh
            .ok_or_else(|| CredentialStoreError("the provider sent no refresh token".into()))?;
        self.account_set(account, refresh).await?;
        let token = AccessToken {
            secret: tokens.access,
            expires: Instant::now() + usable(tokens.expires_in),
        };
        self.access.lock().await.insert(account.clone(), token);
        Ok(())
    }
}

/// Renew a little early.
fn usable(expires_in: u64) -> Duration {
    Duration::from_secs(expires_in.saturating_sub(120).min(86_400))
}

/// Fastmail's JMAP service takes an API token instead of a password.
pub(crate) fn password_credentials(config: &AccountConfig, secret: Secret) -> Credentials {
    let username = config.username.clone();
    if config.provider == Provider::Fastmail && config.protocol == Protocol::Jmap {
        Credentials::OAuth { username, access_token: secret }
    } else {
        Credentials::Password { username, password: secret }
    }
}

impl Vault {
    /// Credentials for checking an account before it is stored.
    pub fn unsaved(config: &AccountConfig, secret: Secret) -> Credentials {
        match config.auth {
            AuthMethod::Password => password_credentials(config, secret),
            AuthMethod::OAuth => {
                Credentials::OAuth { username: config.username.clone(), access_token: secret }
            }
        }
    }
}
