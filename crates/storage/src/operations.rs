//! The journal of local changes that servers have not confirmed yet.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use velora_domain::{AccountId, MailboxId, MessageId};

use crate::{Database, Result, incoming::delete_unplaced};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum OperationKind {
    Read {
        on: bool,
    },
    Starred {
        on: bool,
    },
    Answered,
    Forwarded,
    Keyword {
        name: String,
        on: bool,
    },
    Move,
    /// Uploads a message created here to its target mailbox.
    Append,
    /// Deletes for good.
    Delete,
}

#[derive(Debug, Clone)]
pub struct Operation {
    pub id: i64,
    pub message_id: MessageId,
    pub kind: OperationKind,
    pub mailbox_id: MailboxId,
    pub remote_uid: String,
    pub target_id: Option<MailboxId>,
    pub attempts: u32,
}

/// For the diagnostics page.
#[derive(Debug, Clone)]
pub struct OperationSummary {
    pub id: i64,
    pub account_id: AccountId,
    pub kind: OperationKind,
    pub error: Option<String>,
    pub created_at: i64,
}

#[derive(FromRow)]
struct OperationRow {
    id: i64,
    message_id: String,
    kind: String,
    mailbox_id: Option<String>,
    remote_uid: Option<String>,
    target_id: Option<String>,
    attempts: u32,
    current_mailbox: Option<String>,
    current_uid: Option<String>,
}

impl Database {
    /// Operations the server can carry out now, in order. One whose message has no known server
    /// identifier yet is left out, together with every later one for the same message.
    pub async fn operations_ready(
        &self,
        account: &AccountId,
        limit: u32,
    ) -> Result<Vec<Operation>> {
        let rows: Vec<OperationRow> = sqlx::query_as(
            "SELECT p.id, p.message_id, p.kind, p.mailbox_id, p.remote_uid, p.target_id, p.attempts,
                    COALESCE(n.mailbox_id, l.mailbox_id) AS current_mailbox,
                    CASE WHEN n.id IS NULL THEN l.remote_uid ELSE n.remote_uid END AS current_uid
             FROM pending_operations p
             -- Where the message is on the server once everything before this has been done: where
             -- the next move or deletion takes it from, or else its current place.
             LEFT JOIN pending_operations n ON n.id = (
                 SELECT MIN(id) FROM pending_operations x WHERE x.message_id = p.message_id
                 AND x.id > p.id AND x.mailbox_id IS NOT NULL AND x.error IS NULL)
             LEFT JOIN locations l ON l.id = (
                 SELECT id FROM locations x WHERE x.message_id = p.message_id
                 ORDER BY x.remote_uid IS NULL, x.id LIMIT 1)
             WHERE p.account_id = ? AND p.error IS NULL ORDER BY p.id LIMIT ?",
        )
        .bind(account.as_str())
        .bind(limit)
        .fetch_all(self.reader())
        .await?;
        let mut blocked = std::collections::HashSet::new();
        let mut ready = Vec::new();
        for row in rows {
            let kind: OperationKind = serde_json::from_str(&row.kind)?;
            let place = match kind {
                OperationKind::Move | OperationKind::Delete => row.mailbox_id.zip(row.remote_uid),
                OperationKind::Append => row.target_id.clone().map(|id| (id, String::new())),
                _ => row.current_mailbox.zip(row.current_uid),
            };
            match place {
                Some((mailbox, uid)) if !blocked.contains(&row.message_id) => {
                    ready.push(Operation {
                        id: row.id,
                        message_id: row.message_id.into(),
                        kind,
                        mailbox_id: mailbox.into(),
                        remote_uid: uid,
                        target_id: row.target_id.map(MailboxId),
                        attempts: row.attempts,
                    })
                }
                _ => {
                    blocked.insert(row.message_id);
                }
            }
        }
        Ok(ready)
    }

    /// Marks operations as being carried out, so that a later change cannot rewrite them.
    pub async fn operations_start(&self, ids: &[i64]) -> Result<()> {
        sqlx::query(
            "UPDATE pending_operations SET running = 1, attempts = attempts + 1
             WHERE id IN (SELECT value FROM json_each(?))",
        )
        .bind(serde_json::to_string(ids)?)
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// Removes a confirmed operation. For a move, `new_uid` is the identifier in the new mailbox if
    /// the server reported it. Returns messages that no longer exist.
    pub async fn operation_done(
        &self,
        account: &AccountId,
        operation: &Operation,
        new_uid: Option<&str>,
    ) -> Result<Vec<MessageId>> {
        let mut tx = self.writer().begin().await?;
        sqlx::query("DELETE FROM pending_operations WHERE id = ?")
            .bind(operation.id)
            .execute(&mut *tx)
            .await?;
        if let (Some(target), Some(uid)) = (&operation.target_id, new_uid) {
            // Either the message is still there, or a later move is waiting for this identifier.
            sqlx::query(
                "UPDATE OR IGNORE locations SET remote_uid = ?
                 WHERE message_id = ? AND mailbox_id = ? AND remote_uid IS NULL",
            )
            .bind(uid)
            .bind(operation.message_id.as_str())
            .bind(target.as_str())
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "UPDATE pending_operations SET remote_uid = ?
                 WHERE message_id = ? AND mailbox_id = ? AND remote_uid IS NULL",
            )
            .bind(uid)
            .bind(operation.message_id.as_str())
            .bind(target.as_str())
            .execute(&mut *tx)
            .await?;
        }
        let gone = delete_unplaced(&mut tx, account).await?;
        tx.commit().await?;
        Ok(gone)
    }

    /// Puts operations back after a lost connection.
    pub async fn operations_requeue(&self, account: &AccountId) -> Result<()> {
        sqlx::query(
            "UPDATE pending_operations SET running = 0 WHERE account_id = ? AND running = 1",
        )
        .bind(account.as_str())
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// Records that the server refused an operation. Its mailbox is read again from the start, so
    /// the local copy returns to what the server has.
    pub async fn operation_refused(&self, operation: &Operation, error: &str) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        sqlx::query("UPDATE pending_operations SET running = 0, error = ? WHERE id = ?")
            .bind(error)
            .bind(operation.id)
            .execute(&mut *tx)
            .await?;
        if matches!(operation.kind, OperationKind::Move) {
            sqlx::query(
                "UPDATE OR IGNORE locations SET mailbox_id = ?1, remote_uid = ?2
                 WHERE message_id = ?3 AND mailbox_id = ?4 AND remote_uid IS NULL",
            )
            .bind(operation.mailbox_id.as_str())
            .bind(&operation.remote_uid)
            .bind(operation.message_id.as_str())
            .bind(operation.target_id.as_ref().map(MailboxId::as_str))
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("UPDATE mailboxes SET sync_state = NULL WHERE id = ?")
            .bind(operation.mailbox_id.as_str())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn operations_summary(&self) -> Result<Vec<OperationSummary>> {
        let rows: Vec<(i64, String, String, Option<String>, i64)> = sqlx::query_as(
            "SELECT id, account_id, kind, error, created_at FROM pending_operations
             ORDER BY error IS NULL, id DESC LIMIT 200",
        )
        .fetch_all(self.reader())
        .await?;
        rows.into_iter()
            .map(|(id, account, kind, error, created_at)| {
                Ok(OperationSummary {
                    id,
                    account_id: account.into(),
                    kind: serde_json::from_str(&kind)?,
                    error,
                    created_at,
                })
            })
            .collect()
    }

    /// Clears refused operations from the diagnostics page.
    pub async fn operations_clear_refused(&self) -> Result<()> {
        sqlx::query("DELETE FROM pending_operations WHERE error IS NOT NULL")
            .execute(self.writer())
            .await?;
        Ok(())
    }
}
