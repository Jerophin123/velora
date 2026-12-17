use sqlx::{FromRow, Sqlite, Transaction};
use velora_domain::{
    Account, AccountConfig, AccountId, AuthMethod, Endpoint, Identity, IdentityId, OutgoingSignIn,
    Protocol, Provider, Security,
};

use crate::{Database, Result, StorageError, decode};

#[derive(FromRow)]
struct AccountRow {
    id: String,
    name: String,
    email: String,
    provider: String,
    protocol: String,
    auth: String,
    username: String,
    outgoing_sign_in: String,
    outgoing_username: String,
    sync_days: u32,
    delete_after_days: Option<u32>,
    last_sync_at: Option<i64>,
    in_host: String,
    in_port: u16,
    in_security: String,
    out_host: Option<String>,
    out_port: Option<u16>,
    out_security: Option<String>,
}

impl TryFrom<AccountRow> for Account {
    type Error = StorageError;

    fn try_from(row: AccountRow) -> Result<Self> {
        let outgoing = match (row.out_host, row.out_port, row.out_security) {
            (Some(host), Some(port), Some(security)) => {
                Some(Endpoint { host, port, security: decode(&security, Security::parse)? })
            }
            _ => None,
        };
        Ok(Self {
            id: row.id.into(),
            last_sync_at: row.last_sync_at,
            config: AccountConfig {
                name: row.name,
                email: row.email,
                provider: decode(&row.provider, Provider::parse)?,
                protocol: decode(&row.protocol, Protocol::parse)?,
                auth: decode(&row.auth, AuthMethod::parse)?,
                username: row.username,
                incoming: Endpoint {
                    host: row.in_host,
                    port: row.in_port,
                    security: decode(&row.in_security, Security::parse)?,
                },
                outgoing,
                outgoing_sign_in: decode(&row.outgoing_sign_in, OutgoingSignIn::parse)?,
                outgoing_username: row.outgoing_username,
                sync_days: row.sync_days,
                delete_after_days: row.delete_after_days,
            },
        })
    }
}

#[derive(FromRow)]
struct IdentityRow {
    id: String,
    account_id: String,
    name: String,
    email: String,
    signature: String,
    is_default: bool,
}

impl From<IdentityRow> for Identity {
    fn from(row: IdentityRow) -> Self {
        Self {
            id: row.id.into(),
            account_id: row.account_id.into(),
            name: row.name,
            email: row.email,
            signature: row.signature,
            is_default: row.is_default,
        }
    }
}

async fn write_endpoints(
    tx: &mut Transaction<'_, Sqlite>,
    id: &AccountId,
    config: &AccountConfig,
) -> Result<()> {
    sqlx::query("DELETE FROM account_endpoints WHERE account_id = ?")
        .bind(id.as_str())
        .execute(&mut **tx)
        .await?;
    let endpoints = [("incoming", Some(&config.incoming)), ("outgoing", config.outgoing.as_ref())];
    for (direction, endpoint) in endpoints {
        let Some(endpoint) = endpoint else { continue };
        sqlx::query(
            "INSERT INTO account_endpoints (account_id, direction, host, port, security)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(id.as_str())
        .bind(direction)
        .bind(&endpoint.host)
        .bind(endpoint.port)
        .bind(endpoint.security.as_str())
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}

impl Database {
    /// Adds an account with its first identity and, for POP3, the mailboxes it keeps locally.
    pub async fn account_insert(
        &self,
        id: &AccountId,
        config: &AccountConfig,
        identity_name: &str,
    ) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        sqlx::query(
            "INSERT INTO accounts (id, position, name, email, provider, protocol, auth, username,
                                   sync_days, delete_after_days, outgoing_sign_in,
                                   outgoing_username)
             VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM accounts),
                     ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )
        .bind(id.as_str())
        .bind(&config.name)
        .bind(&config.email)
        .bind(config.provider.as_str())
        .bind(config.protocol.as_str())
        .bind(config.auth.as_str())
        .bind(&config.username)
        .bind(config.sync_days)
        .bind(config.delete_after_days)
        .bind(config.outgoing_sign_in.as_str())
        .bind(&config.outgoing_username)
        .execute(&mut *tx)
        .await?;
        write_endpoints(&mut tx, id, config).await?;
        sqlx::query(
            "INSERT INTO identities (id, account_id, name, email, is_default) VALUES (?, ?, ?, ?, 1)",
        )
        .bind(IdentityId::new().0)
        .bind(id.as_str())
        .bind(identity_name)
        .bind(&config.email)
        .execute(&mut *tx)
        .await?;
        if config.protocol == Protocol::Pop3 {
            let local = [
                ("Inbox", "inbox"),
                ("Sent", "sent"),
                ("Archive", "archive"),
                ("Junk", "junk"),
                ("Trash", "trash"),
            ];
            for (path, role) in local {
                sqlx::query(
                    "INSERT INTO mailboxes (id, account_id, path, role) VALUES (?, ?, ?, ?)",
                )
                .bind(velora_domain::MailboxId::new().0)
                .bind(id.as_str())
                .bind(path)
                .bind(role)
                .execute(&mut *tx)
                .await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn account_update(&self, id: &AccountId, config: &AccountConfig) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        let done = sqlx::query(
            "UPDATE accounts SET name = ?2, email = ?3, provider = ?4, protocol = ?5, auth = ?6,
                    username = ?7, sync_days = ?8, delete_after_days = ?9,
                    outgoing_sign_in = ?10, outgoing_username = ?11 WHERE id = ?1",
        )
        .bind(id.as_str())
        .bind(&config.name)
        .bind(&config.email)
        .bind(config.provider.as_str())
        .bind(config.protocol.as_str())
        .bind(config.auth.as_str())
        .bind(&config.username)
        .bind(config.sync_days)
        .bind(config.delete_after_days)
        .bind(config.outgoing_sign_in.as_str())
        .bind(&config.outgoing_username)
        .execute(&mut *tx)
        .await?;
        if done.rows_affected() == 0 {
            return Err(StorageError::NotFound);
        }
        write_endpoints(&mut tx, id, config).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Removes the account and everything stored for it in the database.
    pub async fn account_delete(&self, id: &AccountId) -> Result<()> {
        sqlx::query("DELETE FROM accounts WHERE id = ?")
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    /// All accounts. The first one is the default for new messages.
    pub async fn accounts(&self) -> Result<Vec<Account>> {
        let rows: Vec<AccountRow> = sqlx::query_as(
            "SELECT a.*, i.host AS in_host, i.port AS in_port, i.security AS in_security,
                    o.host AS out_host, o.port AS out_port, o.security AS out_security
             FROM accounts a
             JOIN account_endpoints i ON i.account_id = a.id AND i.direction = 'incoming'
             LEFT JOIN account_endpoints o ON o.account_id = a.id AND o.direction = 'outgoing'
             ORDER BY a.position",
        )
        .fetch_all(self.reader())
        .await?;
        rows.into_iter().map(Account::try_from).collect()
    }

    pub async fn account(&self, id: &AccountId) -> Result<Account> {
        let accounts = self.accounts().await?;
        accounts.into_iter().find(|account| account.id == *id).ok_or(StorageError::NotFound)
    }

    pub async fn account_make_default(&self, id: &AccountId) -> Result<()> {
        sqlx::query(
            "UPDATE accounts SET position = (SELECT MIN(position) - 1 FROM accounts) WHERE id = ?",
        )
        .bind(id.as_str())
        .execute(self.writer())
        .await?;
        Ok(())
    }

    pub async fn account_synced(&self, id: &AccountId, at: i64) -> Result<()> {
        sqlx::query("UPDATE accounts SET last_sync_at = ? WHERE id = ?")
            .bind(at)
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    pub async fn identities(&self) -> Result<Vec<Identity>> {
        let rows: Vec<IdentityRow> = sqlx::query_as(
            "SELECT i.* FROM identities i JOIN accounts a ON a.id = i.account_id
             ORDER BY a.position, i.is_default DESC, i.id",
        )
        .fetch_all(self.reader())
        .await?;
        Ok(rows.into_iter().map(Identity::from).collect())
    }

    pub async fn identity(&self, id: &IdentityId) -> Result<Identity> {
        let row: Option<IdentityRow> = sqlx::query_as("SELECT * FROM identities WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(self.reader())
            .await?;
        row.map(Identity::from).ok_or(StorageError::NotFound)
    }

    /// Adds or changes an identity. Exactly one per account stays the default.
    pub async fn identity_save(&self, identity: &Identity) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        if identity.is_default {
            sqlx::query("UPDATE identities SET is_default = 0 WHERE account_id = ?")
                .bind(identity.account_id.as_str())
                .execute(&mut *tx)
                .await?;
        }
        sqlx::query(
            "INSERT INTO identities (id, account_id, name, email, signature, is_default)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (id) DO UPDATE SET name = ?3, email = ?4, signature = ?5,
                 is_default = MAX(is_default, ?6)",
        )
        .bind(identity.id.as_str())
        .bind(identity.account_id.as_str())
        .bind(&identity.name)
        .bind(&identity.email)
        .bind(&identity.signature)
        .bind(identity.is_default)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Removes an identity, unless it is its account's default.
    pub async fn identity_delete(&self, id: &IdentityId) -> Result<()> {
        sqlx::query("DELETE FROM identities WHERE id = ? AND is_default = 0")
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }
}
