use sqlx::FromRow;
use velora_domain::CryptoKind;

use crate::{Database, Result};

/// A public key or certificate.
#[derive(Debug, Clone)]
pub struct StoredKey {
    pub fingerprint: String,
    pub kind: CryptoKind,
    pub email: String,
    pub name: String,
    pub public_key: Vec<u8>,
    pub has_private: bool,
    pub expires_at: Option<i64>,
}

#[derive(FromRow)]
struct KeyRow {
    fingerprint: String,
    kind: String,
    email: String,
    name: String,
    public_key: Vec<u8>,
    has_private: bool,
    expires_at: Option<i64>,
}

impl Database {
    pub async fn crypto_keys(&self) -> Result<Vec<StoredKey>> {
        let rows: Vec<KeyRow> =
            sqlx::query_as("SELECT * FROM crypto_keys ORDER BY has_private DESC, email")
                .fetch_all(self.reader())
                .await?;
        rows.into_iter()
            .map(|row| {
                Ok(StoredKey {
                    fingerprint: row.fingerprint,
                    kind: crate::decode(&row.kind, CryptoKind::parse)?,
                    email: row.email,
                    name: row.name,
                    public_key: row.public_key,
                    has_private: row.has_private,
                    expires_at: row.expires_at,
                })
            })
            .collect()
    }

    pub async fn crypto_key_save(&self, key: &StoredKey) -> Result<()> {
        sqlx::query(
            "INSERT INTO crypto_keys (fingerprint, kind, email, name, public_key, has_private, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT (kind, fingerprint) DO UPDATE SET email = ?3, name = ?4, public_key = ?5,
                 has_private = MAX(has_private, ?6), expires_at = ?7",
        )
        .bind(&key.fingerprint)
        .bind(key.kind.as_str())
        .bind(&key.email)
        .bind(&key.name)
        .bind(&key.public_key)
        .bind(key.has_private)
        .bind(key.expires_at)
        .execute(self.writer())
        .await?;
        Ok(())
    }

    pub async fn crypto_key_delete(&self, kind: CryptoKind, fingerprint: &str) -> Result<()> {
        sqlx::query("DELETE FROM crypto_keys WHERE kind = ? AND fingerprint = ?")
            .bind(kind.as_str())
            .bind(fingerprint)
            .execute(self.writer())
            .await?;
        Ok(())
    }
}
