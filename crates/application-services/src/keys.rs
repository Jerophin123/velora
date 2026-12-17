use velora_domain::{Address, CryptoKind, IdentityId};
use velora_protocol_core::Secret;
use velora_security::pgp::{Certificate, PgpError, PrivateKey};
use velora_storage::StoredKey;

use crate::{ErrorKind, Result, ServiceError, Services};

dto! {
    /// An OpenPGP key. The private part never leaves the core.
    pub struct KeyInfo {
        pub fingerprint: String,
        pub name: String,
        pub email: String,
        pub has_private: bool,
        pub expires_at: Option<i64>,
        pub usable: bool,
    }
}

fn private_name(fingerprint: &str) -> String {
    format!("openpgp/{fingerprint}")
}

impl Services {
    pub async fn keys(&self) -> Result<Vec<KeyInfo>> {
        let keys = self.db.crypto_keys().await?;
        Ok(keys
            .into_iter()
            .map(|key| KeyInfo {
                usable: Certificate::parse(&key.public_key).is_ok_and(|key| key.is_usable()),
                fingerprint: key.fingerprint,
                name: key.name,
                email: key.email,
                has_private: key.has_private,
                expires_at: key.expires_at,
            })
            .collect())
    }

    pub(crate) async fn certificates(&self) -> Result<Vec<Certificate>> {
        let keys = self.db.crypto_keys().await?;
        Ok(keys.iter().filter_map(|key| Certificate::parse(&key.public_key).ok()).collect())
    }

    async fn private_key(&self, fingerprint: &str) -> Result<PrivateKey> {
        let stored = self.vault.get(private_name(fingerprint)).await?;
        let stored = stored.ok_or_else(|| {
            let message = "The private key is missing from the system’s credential store.";
            ServiceError::new(ErrorKind::Credentials, message)
        })?;
        Ok(PrivateKey::import(stored.expose().as_bytes(), &Secret::new(String::new()))?)
    }

    pub(crate) async fn private_keys(&self) -> Result<Vec<PrivateKey>> {
        let mut keys = Vec::new();
        for key in self.db.crypto_keys().await?.iter().filter(|key| key.has_private) {
            match self.private_key(&key.fingerprint).await {
                Ok(key) => keys.push(key),
                Err(error) => tracing::warn!(%error, "a private key could not be read"),
            }
        }
        Ok(keys)
    }

    pub(crate) async fn private_key_of(&self, email: &str) -> Result<PrivateKey> {
        let keys = self.db.crypto_keys().await?;
        let key = keys.iter().find(|key| {
            key.has_private
                && Certificate::parse(&key.public_key).is_ok_and(|key| {
                    key.is_usable()
                        && key.users().iter().any(|user| user.email.eq_ignore_ascii_case(email))
                })
        });
        let key = key.ok_or_else(|| {
            let message = format!("You have no usable private OpenPGP key for {email}.");
            ServiceError::new(ErrorKind::Crypto, message)
        })?;
        self.private_key(&key.fingerprint).await
    }

    async fn key_store(
        &self,
        certificate: &Certificate,
        private: Option<&PrivateKey>,
    ) -> Result<()> {
        let fingerprint = certificate.fingerprint();
        let known =
            self.db.crypto_keys().await?.into_iter().find(|key| key.fingerprint == fingerprint);
        if let Some(private) = private {
            self.vault.set(private_name(&fingerprint), private.to_armored()?).await?;
        }
        let owner = certificate.users().into_iter().next().unwrap_or_else(|| Address::new("", ""));
        let key = StoredKey {
            fingerprint,
            kind: CryptoKind::OpenPgp,
            email: owner.email,
            name: owner.name,
            public_key: certificate.to_bytes()?,
            has_private: private.is_some() || known.is_some_and(|key| key.has_private),
            expires_at: certificate.expires_at(),
        };
        self.db.crypto_key_save(&key).await?;
        self.opened.clear();
        Ok(())
    }

    /// Creates a key pair for an identity.
    pub async fn key_generate(&self, identity: &IdentityId) -> Result<()> {
        let owner = self.db.identity(identity).await?.address();
        let key = tokio::task::spawn_blocking(move || PrivateKey::generate(&owner))
            .await
            .map_err(|_| ServiceError::new(ErrorKind::Crypto, "The key could not be created."))??;
        self.key_store(&key.certificate()?, Some(&key)).await
    }

    /// Adds a public key, or a private key together with its public part.
    pub async fn key_import(&self, data: &[u8], passphrase: &str) -> Result<()> {
        match PrivateKey::import(data, &Secret::new(passphrase.to_owned())) {
            Ok(key) => self.key_store(&key.certificate()?, Some(&key)).await,
            Err(PgpError::NoPrivateKey) => self.key_store(&Certificate::parse(data)?, None).await,
            Err(error) => Err(error.into()),
        }
    }

    /// The armored key. With `private`, it has no passphrase and must be kept safe.
    pub async fn key_export(&self, fingerprint: &str, private: bool) -> Result<Secret> {
        let keys = self.db.crypto_keys().await?;
        let key = keys.iter().find(|key| key.fingerprint == fingerprint);
        let key = key.ok_or(velora_storage::StorageError::NotFound)?;
        if private {
            return Ok(self.private_key(&key.fingerprint).await?.to_armored()?);
        }
        Ok(Secret::new(Certificate::parse(&key.public_key)?.to_armored()?))
    }

    pub async fn key_delete(&self, fingerprint: &str) -> Result<()> {
        self.db.crypto_key_delete(CryptoKind::OpenPgp, fingerprint).await?;
        self.opened.clear();
        Ok(self.vault.delete(private_name(fingerprint)).await?)
    }
}
