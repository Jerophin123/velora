use std::{collections::HashMap, sync::Mutex, sync::PoisonError};

use velora_auth::{OAuthFlow, TokenSet, Vault};
use velora_domain::{
    Account, AccountConfig, AccountId, AccountStatus, ActivityKind, AuthMethod, Endpoint, Identity,
    IdentityId, OutgoingSignIn, Protocol, Provider, Security,
};
use velora_protocol_core::{Credentials, Secret};
use velora_provider_integrations::{discover, preset, provider_of};

use crate::{ErrorKind, Result, ServiceError, Services};

dto! {
    pub struct AccountInfo {
        pub account: Account,
        pub status: AccountStatus,
        /// Changes made here that the server has not confirmed yet.
        pub pending: u32,
        pub identities: Vec<Identity>,
    }
}

dto! {
    /// Settings proposed for a new account.
    pub struct AccountSuggestion {
        pub config: AccountConfig,
        /// False if the servers are only a guess that the person should check.
        pub found: bool,
        /// Ways to sign in that work in this build. Empty if there is none.
        pub sign_in: Vec<AuthMethod>,
        pub app_password_url: Option<String>,
    }
}

dto! {
    pub struct ConnectionResult {
        pub capabilities: Vec<String>,
        pub mailboxes: Option<u32>,
        pub incoming_ms: u32,
        pub outgoing_ms: Option<u32>,
    }
}

/// How the person proves who they are. Arrives from the interface and is never sent back.
#[derive(serde::Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(export))]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SignInProof {
    Password {
        password: String,
    },
    /// A completed browser sign-in.
    Browser {
        sign_in_id: String,
    },
}

dto! {
    pub struct BrowserSignIn {
        pub sign_in_id: String,
        /// Opened in the system browser by the shell.
        pub url: String,
    }
}

/// Browser sign-ins that have started or finished but are not yet part of an account.
#[derive(Default)]
pub struct SignIns {
    waiting: Mutex<HashMap<String, OAuthFlow>>,
    finished: Mutex<HashMap<String, TokenSet>>,
    cancelled: tokio::sync::Notify,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn outgoing_of(
    config: &AccountConfig,
    incoming: &Credentials,
    password: Option<String>,
) -> Result<Option<Credentials>> {
    Ok(match config.outgoing_sign_in {
        OutgoingSignIn::Same => Some(incoming.clone()),
        OutgoingSignIn::None => None,
        OutgoingSignIn::Own => {
            let password = password.filter(|password| !password.is_empty()).ok_or_else(|| {
                ServiceError::invalid("Please enter the password of the outgoing server.")
            })?;
            Some(Credentials::Password {
                username: config.outgoing_username.clone(),
                password: Secret::new(password),
            })
        }
    })
}

impl Services {
    pub(crate) fn status_of(&self, id: &AccountId) -> AccountStatus {
        let known = self.engine.statuses().remove(id);
        known.unwrap_or(AccountStatus::Connecting { again: false })
    }

    pub async fn accounts(&self) -> Result<Vec<AccountInfo>> {
        let changes = self.db.operations_summary().await?;
        let identities = self.db.identities().await?;
        let accounts = self.db.accounts().await?;
        Ok(accounts
            .into_iter()
            .map(|account| AccountInfo {
                status: self.status_of(&account.id),
                pending: changes
                    .iter()
                    .filter(|c| c.account_id == account.id && c.error.is_none())
                    .count()
                    .try_into()
                    .unwrap_or(u32::MAX),
                identities: identities
                    .iter()
                    .filter(|i| i.account_id == account.id)
                    .cloned()
                    .collect(),
                account,
            })
            .collect())
    }

    /// Finds the servers for an address. `provider` is what the person chose, if anything.
    pub async fn account_suggest(
        &self,
        email: &str,
        provider: Option<Provider>,
        protocol: Option<Protocol>,
    ) -> Result<AccountSuggestion> {
        let email = email.trim();
        velora_domain::Address::new("", email).validate()?;
        let protocol = protocol.unwrap_or(Protocol::Imap);
        let known = match provider {
            Some(Provider::Custom) => None,
            Some(provider) => Some(provider),
            None => provider_of(email),
        };
        if let Some(provider) = known
            && let Some(preset) = preset(provider, protocol)
        {
            let mut sign_in = Vec::new();
            if self.vault.clients().get(provider).is_some() && protocol == Protocol::Imap {
                sign_in.push(AuthMethod::OAuth);
            }
            if preset.app_password_url.is_some() {
                sign_in.push(AuthMethod::Password);
            }
            return Ok(AccountSuggestion {
                config: AccountConfig {
                    name: email.to_owned(),
                    email: email.to_owned(),
                    provider,
                    protocol,
                    auth: sign_in.first().copied().unwrap_or(AuthMethod::OAuth),
                    username: email.to_owned(),
                    incoming: preset.incoming,
                    outgoing: preset.outgoing,
                    outgoing_sign_in: OutgoingSignIn::Same,
                    outgoing_username: String::new(),
                    sync_days: 90,
                    delete_after_days: None,
                },
                found: true,
                sign_in,
                app_password_url: preset.app_password_url.map(str::to_owned),
            });
        }
        let found = discover(&self.tls, email, protocol).await?;
        let domain = email.rsplit_once('@').map_or("", |(_, domain)| domain);
        let guess =
            |name: &str, port| Endpoint::new(format!("{name}.{domain}"), port, Security::Tls);
        let config = AccountConfig {
            name: email.to_owned(),
            email: email.to_owned(),
            provider: Provider::Custom,
            protocol,
            auth: AuthMethod::Password,
            username: found
                .as_ref()
                .map_or_else(|| email.to_owned(), |found| found.username.clone()),
            incoming: match (&found, protocol) {
                (Some(found), _) => found.incoming.clone(),
                (None, Protocol::Imap) => guess("imap", 993),
                (None, Protocol::Pop3) => guess("pop", 995),
                (None, Protocol::Jmap) => Endpoint::new(domain, 443, Security::Tls),
            },
            outgoing: match (&found, protocol) {
                (Some(found), _) => found.outgoing.clone(),
                (None, Protocol::Jmap) => None,
                (None, _) => Some(guess("smtp", 465)),
            },
            outgoing_sign_in: found.as_ref().map_or(OutgoingSignIn::Same, |f| f.outgoing_sign_in),
            outgoing_username: String::new(),
            sync_days: 90,
            delete_after_days: None,
        };
        Ok(AccountSuggestion {
            config,
            found: found.is_some(),
            sign_in: vec![AuthMethod::Password],
            app_password_url: None,
        })
    }

    /// Prepares a sign-in with the provider's own page.
    pub async fn sign_in_start(&self, provider: Provider, email: &str) -> Result<BrowserSignIn> {
        let client = self.vault.clients().get(provider).ok_or_else(|| {
            ServiceError::new(
                ErrorKind::Auth,
                "This build of VELORA has no sign-in for this provider.",
            )
        })?;
        let flow = OAuthFlow::start(client, email).await?;
        let started = BrowserSignIn { sign_in_id: AccountId::new().0, url: flow.url.clone() };
        // Only one person is signing in, so an older attempt has been given up.
        let mut waiting = lock(&self.sign_ins.waiting);
        waiting.clear();
        waiting.insert(started.sign_in_id.clone(), flow);
        Ok(started)
    }

    /// Waits until the person has finished in the browser.
    pub async fn sign_in_finish(&self, id: &str) -> Result<()> {
        let flow = lock(&self.sign_ins.waiting).remove(id);
        let flow =
            flow.ok_or_else(|| ServiceError::new(ErrorKind::NotFound, "This sign-in has ended."))?;
        let tokens = tokio::select! {
            tokens = flow.finish(&self.tls) => tokens?,
            () = self.sign_ins.cancelled.notified() => return Err(velora_auth::OAuthError::Cancelled.into()),
        };
        lock(&self.sign_ins.finished).insert(id.to_owned(), tokens);
        Ok(())
    }

    pub fn sign_in_cancel(&self) {
        lock(&self.sign_ins.waiting).clear();
        lock(&self.sign_ins.finished).clear();
        self.sign_ins.cancelled.notify_waiters();
    }

    /// Signs in to the account's servers without storing anything.
    pub async fn account_check_new(
        &self,
        config: &AccountConfig,
        proof: &SignInProof,
        outgoing_password: Option<String>,
    ) -> Result<ConnectionResult> {
        config.validate()?;
        let incoming = self.credentials_of(config, proof)?;
        let outgoing = outgoing_of(config, &incoming, outgoing_password)?;
        self.check(config, &incoming, outgoing.as_ref()).await
    }

    fn credentials_of(&self, config: &AccountConfig, proof: &SignInProof) -> Result<Credentials> {
        let secret = match (proof, config.auth) {
            (SignInProof::Password { password }, AuthMethod::Password) if !password.is_empty() => {
                Secret::new(password.clone())
            }
            (SignInProof::Browser { sign_in_id }, AuthMethod::OAuth) => {
                let finished = lock(&self.sign_ins.finished);
                let tokens = finished.get(sign_in_id).ok_or_else(sign_in_again)?;
                tokens.access.clone()
            }
            (_, AuthMethod::OAuth) => return Err(sign_in_again()),
            _ => return Err(ServiceError::invalid("Please enter your password.")),
        };
        Ok(Vault::unsaved(config, secret))
    }

    async fn check(
        &self,
        config: &AccountConfig,
        credentials: &Credentials,
        outgoing: Option<&Credentials>,
    ) -> Result<ConnectionResult> {
        match velora_sync_engine::check(&self.tls, config, credentials, outgoing).await {
            Ok(report) => Ok(ConnectionResult {
                capabilities: report.capabilities,
                mailboxes: report.mailboxes.and_then(|count| count.try_into().ok()),
                incoming_ms: report.incoming_ms.try_into().unwrap_or(u32::MAX),
                outgoing_ms: report.outgoing_ms.map(|ms| ms.try_into().unwrap_or(u32::MAX)),
            }),
            Err((_, incoming, error)) => {
                let server = if incoming { "Incoming" } else { "Outgoing" };
                let host = if incoming { Some(&config.incoming) } else { config.outgoing.as_ref() };
                let host = host.map(|endpoint| endpoint.host.as_str()).unwrap_or_default();
                let mut error = ServiceError::from(error);
                error.message = format!("{server} mail ({host}): {}", error.message);
                Err(error)
            }
        }
    }

    /// Adds an account after signing in to it successfully.
    pub async fn account_add(
        &self,
        config: AccountConfig,
        proof: SignInProof,
        outgoing_password: Option<String>,
        display_name: &str,
    ) -> Result<AccountInfo> {
        let existing = self.db.accounts().await?;
        if existing.iter().any(|a| {
            a.config.email.eq_ignore_ascii_case(&config.email)
                && a.config.incoming == config.incoming
        }) {
            return Err(ServiceError::invalid("This account has already been added."));
        }
        self.account_check_new(&config, &proof, outgoing_password.clone()).await?;
        let id = AccountId::new();
        // First the secret, then the account: an account without a password would not work, while
        // a leftover secret is removed right here.
        self.store_proof(&id, proof).await?;
        if let Err(error) = self.store_outgoing(&id, &config, outgoing_password).await {
            let _ = self.vault.account_forget(&id).await;
            return Err(error);
        }
        if let Err(error) = self.db.account_insert(&id, &config, display_name.trim()).await {
            let _ = self.vault.account_forget(&id).await;
            return Err(error.into());
        }
        self.db.activity_add(ActivityKind::AccountConnected, Some(&id), &config.email).await?;
        self.engine.start_account(self.db.account(&id).await?);
        self.engine.notify_accounts();
        let added = self.accounts().await?.into_iter().find(|info| info.account.id == id);
        added.ok_or_else(|| velora_storage::StorageError::NotFound.into())
    }

    async fn store_proof(&self, id: &AccountId, proof: SignInProof) -> Result<()> {
        match proof {
            SignInProof::Password { password } => {
                self.vault.account_set(id, Secret::new(password)).await?;
            }
            SignInProof::Browser { sign_in_id } => {
                let tokens = lock(&self.sign_ins.finished).remove(&sign_in_id);
                self.vault.account_signed_in(id, tokens.ok_or_else(sign_in_again)?).await?;
            }
        }
        Ok(())
    }

    /// Keeps the outgoing server's own password, or forgets one that is no longer needed.
    async fn store_outgoing(
        &self,
        id: &AccountId,
        config: &AccountConfig,
        password: Option<String>,
    ) -> Result<()> {
        if config.outgoing_sign_in != OutgoingSignIn::Own {
            self.vault.outgoing_set(id, None).await?;
        } else if let Some(password) = password {
            self.vault.outgoing_set(id, Some(Secret::new(password))).await?;
        }
        Ok(())
    }

    /// Changes an account. With `proof`, also its password or sign-in. New servers and secrets are
    /// tried first, so a typing mistake cannot break a working account.
    pub async fn account_update(
        &self,
        id: &AccountId,
        config: AccountConfig,
        proof: Option<SignInProof>,
        outgoing_password: Option<String>,
    ) -> Result<()> {
        config.validate()?;
        let current = self.db.account(id).await?;
        if current.config.protocol != config.protocol {
            return Err(ServiceError::invalid("To use another protocol, add the account again."));
        }
        let servers = |c: &AccountConfig| {
            (
                (c.incoming.clone(), c.outgoing.clone(), c.username.clone(), c.auth),
                (c.outgoing_sign_in, c.outgoing_username.clone()),
            )
        };
        let outgoing_password = outgoing_password.filter(|password| !password.is_empty());
        if proof.is_some()
            || outgoing_password.is_some()
            || servers(&current.config) != servers(&config)
        {
            let changed = Account { config: config.clone(), ..current };
            let incoming = match &proof {
                Some(proof) => self.credentials_of(&config, proof)?,
                None => self.vault.credentials(&changed).await?,
            };
            let keep =
                config.outgoing_sign_in == OutgoingSignIn::Own && outgoing_password.is_none();
            let outgoing = if keep {
                self.vault.outgoing_credentials(&changed).await?
            } else {
                outgoing_of(&config, &incoming, outgoing_password.clone())?
            };
            self.check(&config, &incoming, outgoing.as_ref()).await?;
        }
        if let Some(proof) = proof {
            self.store_proof(id, proof).await?;
        }
        self.store_outgoing(id, &config, outgoing_password).await?;
        self.db.account_update(id, &config).await?;
        self.engine.start_account(self.db.account(id).await?);
        self.engine.notify_accounts();
        Ok(())
    }

    /// Tries the stored settings of an account.
    pub async fn account_check(&self, id: &AccountId) -> Result<ConnectionResult> {
        let account = self.db.account(id).await?;
        let credentials = self.vault.credentials(&account).await?;
        let outgoing = self.vault.outgoing_credentials(&account).await?;
        self.check(&account.config, &credentials, outgoing.as_ref()).await
    }

    /// Removes an account and everything stored for it here. Nothing changes on the server.
    pub async fn account_remove(&self, id: &AccountId) -> Result<()> {
        let account = self.db.account(id).await?;
        self.engine.stop_account(id);
        for draft in self.db.drafts().await?.into_iter().filter(|draft| draft.account_id == *id) {
            self.files.remove(&self.files.outgoing(&draft.id)).await;
            for attachment in &draft.attachments {
                self.files.remove(&self.files.draft_attachment(&attachment.id)).await;
            }
        }
        self.db.account_delete(id).await?;
        self.db.activity_add(ActivityKind::AccountRemoved, Some(id), &account.config.email).await?;
        self.engine.notify_accounts();
        self.engine.notify_changed();
        self.engine.clean_up().await;
        // Last, so that a credential store that is locked does not leave half an account behind.
        Ok(self.vault.account_forget(id).await?)
    }

    pub async fn account_make_default(&self, id: &AccountId) -> Result<()> {
        Ok(self.db.account_make_default(id).await?)
    }

    pub async fn identity_save(&self, mut identity: Identity) -> Result<Identity> {
        identity.name = identity.name.trim().to_owned();
        identity.email = identity.email.trim().to_owned();
        identity.address().validate()?;
        if identity.id.as_str().is_empty() {
            identity.id = IdentityId::new();
        }
        self.db.account(&identity.account_id).await?;
        self.db.identity_save(&identity).await?;
        Ok(self.db.identity(&identity.id).await?)
    }

    pub async fn identity_delete(&self, id: &IdentityId) -> Result<()> {
        Ok(self.db.identity_delete(id).await?)
    }
}

fn sign_in_again() -> ServiceError {
    ServiceError::new(ErrorKind::Auth, "Please sign in with your provider again.")
}
