//! Changes the person makes. Each one updates local state and the journal in one transaction.

use sqlx::{Sqlite, Transaction};
use velora_domain::{LabelId, MailboxId, MailboxRole, MessageId, Protocol, now_ms};

use crate::{
    Database, OperationKind, Result, StorageError,
    incoming::{add_location, delete_unplaced},
};

/// The account of a message, and whether its server takes changes.
async fn owner(tx: &mut Transaction<'_, Sqlite>, id: &MessageId) -> Result<Option<(String, bool)>> {
    let row: Option<(String, String)> = sqlx::query_as(
        "SELECT a.id, a.protocol FROM messages m JOIN accounts a ON a.id = m.account_id WHERE m.id = ?",
    )
    .bind(id.as_str())
    .fetch_optional(&mut **tx)
    .await?;
    Ok(row.map(|(account, protocol)| (account, protocol != Protocol::Pop3.as_str())))
}

async fn journal(
    tx: &mut Transaction<'_, Sqlite>,
    account: &str,
    id: &MessageId,
    kind: &OperationKind,
    source: Option<(&str, Option<&str>)>,
    target: Option<&MailboxId>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO pending_operations (account_id, message_id, kind, mailbox_id, remote_uid, target_id, created_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(account)
    .bind(id.as_str())
    .bind(serde_json::to_string(kind)?)
    .bind(source.map(|(mailbox, _)| mailbox))
    .bind(source.and_then(|(_, uid)| uid))
    .bind(target.map(MailboxId::as_str))
    .bind(now_ms())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

impl Database {
    /// Applies a flag to messages that do not have it yet. Returns those that changed.
    pub async fn flag_set(
        &self,
        ids: &[MessageId],
        kind: &OperationKind,
    ) -> Result<Vec<MessageId>> {
        let (statement, on) = match kind {
            OperationKind::Read { on } => {
                ("UPDATE messages SET read = ?1 WHERE id = ?2 AND read <> ?1", *on)
            }
            OperationKind::Starred { on } => {
                ("UPDATE messages SET starred = ?1 WHERE id = ?2 AND starred <> ?1", *on)
            }
            OperationKind::Answered => {
                ("UPDATE messages SET answered = ?1 WHERE id = ?2 AND answered <> ?1", true)
            }
            OperationKind::Forwarded => {
                ("UPDATE messages SET forwarded = ?1 WHERE id = ?2 AND forwarded <> ?1", true)
            }
            _ => return Err(StorageError::Value("not a flag".to_owned())),
        };
        let mut changed = Vec::new();
        let mut tx = self.writer().begin().await?;
        for id in ids {
            let done = sqlx::query(statement).bind(on).bind(id.as_str()).execute(&mut *tx).await?;
            if done.rows_affected() == 0 {
                continue;
            }
            if let Some((account, true)) = owner(&mut tx, id).await? {
                // The opposite change may still be waiting, in which case the two cancel out.
                let opposite = match kind {
                    OperationKind::Read { on } => Some(OperationKind::Read { on: !on }),
                    OperationKind::Starred { on } => Some(OperationKind::Starred { on: !on }),
                    _ => None,
                };
                let cancelled = match opposite {
                    Some(opposite) => {
                        sqlx::query(
                            "DELETE FROM pending_operations
                             WHERE message_id = ? AND kind = ? AND running = 0 AND error IS NULL",
                        )
                        .bind(id.as_str())
                        .bind(serde_json::to_string(&opposite)?)
                        .execute(&mut *tx)
                        .await?
                        .rows_affected()
                            > 0
                    }
                    None => false,
                };
                if !cancelled {
                    journal(&mut tx, &account, id, kind, None, None).await?;
                }
            }
            changed.push(id.clone());
        }
        tx.commit().await?;
        Ok(changed)
    }

    pub async fn label_set(&self, ids: &[MessageId], label: &LabelId, on: bool) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        let keyword: Option<String> = sqlx::query_scalar("SELECT keyword FROM labels WHERE id = ?")
            .bind(label.as_str())
            .fetch_optional(&mut *tx)
            .await?;
        let name = keyword.ok_or(StorageError::NotFound)?;
        for id in ids {
            let statement = if on {
                "INSERT OR IGNORE INTO message_labels (message_id, label_id) SELECT id, ?2 FROM messages WHERE id = ?1"
            } else {
                "DELETE FROM message_labels WHERE message_id = ?1 AND label_id = ?2"
            };
            let done = sqlx::query(statement)
                .bind(id.as_str())
                .bind(label.as_str())
                .execute(&mut *tx)
                .await?;
            if done.rows_affected() > 0
                && let Some((account, true)) = owner(&mut tx, id).await?
            {
                let kind = OperationKind::Keyword { name: name.clone(), on };
                journal(&mut tx, &account, id, &kind, None, None).await?;
            }
        }
        tx.commit().await?;
        Ok(())
    }

    /// Moves messages to a mailbox of their own account. Messages already there stay as they are.
    ///
    /// With `from`, only that copy moves. Otherwise the copy in the most prominent mailbox does.
    pub async fn messages_move(
        &self,
        ids: &[MessageId],
        target: &MailboxId,
        from: Option<&MailboxId>,
    ) -> Result<Vec<MessageId>> {
        let mut moved = Vec::new();
        let mut tx = self.writer().begin().await?;
        let target_account: Option<String> =
            sqlx::query_scalar("SELECT account_id FROM mailboxes WHERE id = ?")
                .bind(target.as_str())
                .fetch_optional(&mut *tx)
                .await?;
        let target_account = target_account.ok_or(StorageError::NotFound)?;
        for id in ids {
            let Some((account, remote)) = owner(&mut tx, id).await? else { continue };
            if account != target_account {
                return Err(StorageError::OtherAccount);
            }
            let source: Option<(i64, String, Option<String>, i64)> = sqlx::query_as(
                "SELECT l.id, l.mailbox_id, l.remote_uid, l.received_at FROM locations l
                 JOIN mailboxes b ON b.id = l.mailbox_id
                 WHERE l.message_id = ?1 AND (?2 IS NULL OR l.mailbox_id = ?2)
                 ORDER BY b.role IS 'inbox' DESC, b.role IS 'all', l.id LIMIT 1",
            )
            .bind(id.as_str())
            .bind(from.map(MailboxId::as_str))
            .fetch_optional(&mut *tx)
            .await?;
            let Some((location, mailbox, uid, received_at)) = source else { continue };
            if mailbox == target.as_str() {
                continue;
            }
            sqlx::query("DELETE FROM locations WHERE id = ?")
                .bind(location)
                .execute(&mut *tx)
                .await?;
            // A waiting move that has not started is redirected instead of followed by another.
            let waiting: Option<(i64, String, Option<String>)> = sqlx::query_as(
                "SELECT id, mailbox_id, remote_uid FROM pending_operations
                 WHERE message_id = ? AND target_id = ? AND running = 0 AND error IS NULL
                 ORDER BY id DESC LIMIT 1",
            )
            .bind(id.as_str())
            .bind(&mailbox)
            .fetch_optional(&mut *tx)
            .await?;
            let here: Option<i64> = sqlx::query_scalar(
                "SELECT id FROM locations WHERE message_id = ? AND mailbox_id = ?",
            )
            .bind(id.as_str())
            .bind(target.as_str())
            .fetch_optional(&mut *tx)
            .await?;
            match waiting.filter(|_| remote && uid.is_none()) {
                Some((operation, origin, origin_uid)) if origin == target.as_str() => {
                    // Moved back before the server heard about it: nothing to do after all.
                    sqlx::query("DELETE FROM pending_operations WHERE id = ?")
                        .bind(operation)
                        .execute(&mut *tx)
                        .await?;
                    add_location(&mut tx, id, target, origin_uid.as_deref(), received_at).await?;
                }
                Some((operation, ..)) => {
                    sqlx::query("UPDATE pending_operations SET target_id = ? WHERE id = ?")
                        .bind(target.as_str())
                        .bind(operation)
                        .execute(&mut *tx)
                        .await?;
                    add_location(&mut tx, id, target, None, received_at).await?;
                }
                None => {
                    if remote {
                        let source = Some((mailbox.as_str(), uid.as_deref()));
                        journal(&mut tx, &account, id, &OperationKind::Move, source, Some(target))
                            .await?;
                    }
                    if here.is_none() {
                        add_location(&mut tx, id, target, None, received_at).await?;
                    }
                }
            }
            moved.push(id.clone());
        }
        tx.commit().await?;
        Ok(moved)
    }

    /// Deletes messages for good. Returns those whose files can go now; the rest follow once the
    /// server confirms.
    pub async fn messages_delete(&self, ids: &[MessageId]) -> Result<Vec<MessageId>> {
        let mut tx = self.writer().begin().await?;
        let mut gone = Vec::new();
        for id in ids {
            let Some((account, remote)) = owner(&mut tx, id).await? else { continue };
            let locations: Vec<(String, Option<String>)> = sqlx::query_as(
                "DELETE FROM locations WHERE message_id = ? RETURNING mailbox_id, remote_uid",
            )
            .bind(id.as_str())
            .fetch_all(&mut *tx)
            .await?;
            // Nothing else needs to reach the server for a message that is going away.
            sqlx::query(
                "DELETE FROM pending_operations
                 WHERE message_id = ? AND mailbox_id IS NULL AND running = 0",
            )
            .bind(id.as_str())
            .execute(&mut *tx)
            .await?;
            if remote {
                for (mailbox, uid) in &locations {
                    let source = Some((mailbox.as_str(), uid.as_deref()));
                    journal(&mut tx, &account, id, &OperationKind::Delete, source, None).await?;
                }
            }
            gone.extend(delete_unplaced(&mut tx, &velora_domain::AccountId(account)).await?);
        }
        tx.commit().await?;
        Ok(gone)
    }

    /// Hides messages until `until`, or shows them again.
    pub async fn snooze(&self, ids: &[MessageId], until: Option<i64>) -> Result<()> {
        sqlx::query(
            "UPDATE messages SET snoozed_until = ? WHERE id IN (SELECT value FROM json_each(?))",
        )
        .bind(until)
        .bind(serde_json::to_string(ids)?)
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// Returns due messages to the inbox, to the top of the list.
    pub async fn snooze_wake(&self, now: i64) -> Result<Vec<MessageId>> {
        let mut tx = self.writer().begin().await?;
        let ids: Vec<String> = sqlx::query_scalar(
            "UPDATE messages SET snoozed_until = NULL, received_at = snoozed_until
             WHERE snoozed_until <= ? RETURNING id",
        )
        .bind(now)
        .fetch_all(&mut *tx)
        .await?;
        for id in &ids {
            sqlx::query(
                "UPDATE locations SET received_at = (SELECT received_at FROM messages WHERE id = ?1)
                 WHERE message_id = ?1",
            )
            .bind(id)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(ids.into_iter().map(MessageId).collect())
    }

    pub async fn next_snooze(&self) -> Result<Option<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT MIN(snoozed_until) FROM messages WHERE snoozed_until IS NOT NULL",
        )
        .fetch_one(self.reader())
        .await?)
    }

    /// Adds the copy of a sent message. With `upload`, the server does not keep one by itself, so
    /// the journal uploads it.
    pub async fn local_copy_insert(
        &self,
        account: &velora_domain::AccountId,
        mailbox: &MailboxId,
        message: &velora_domain::Envelope,
        upload: bool,
    ) -> Result<Option<MessageId>> {
        let ids =
            self.messages_insert(account, mailbox, std::slice::from_ref(message), false).await?;
        if let (Some(id), true) = (ids.first(), upload) {
            let mut tx = self.writer().begin().await?;
            journal(&mut tx, account.as_str(), id, &OperationKind::Append, None, Some(mailbox))
                .await?;
            tx.commit().await?;
        }
        sqlx::query(
            "UPDATE locations SET remote_uid = NULL WHERE mailbox_id = ? AND remote_uid = ?",
        )
        .bind(mailbox.as_str())
        .bind(&message.remote_uid)
        .execute(self.writer())
        .await?;
        Ok(ids.into_iter().next())
    }

    /// Where each role lives for the accounts of these messages.
    pub async fn role_targets(
        &self,
        ids: &[MessageId],
        role: MailboxRole,
    ) -> Result<Vec<(MessageId, Option<MailboxId>)>> {
        // Gmail has no archive: a message is archived once it is only in All Mail.
        let fallback = if role == MailboxRole::Archive { MailboxRole::All } else { role };
        let rows: Vec<(String, Option<String>)> = sqlx::query_as(
            "SELECT m.id, (SELECT b.id FROM mailboxes b WHERE b.account_id = m.account_id
                 AND b.role IN (?2, ?3) ORDER BY b.role = ?2 DESC LIMIT 1)
             FROM messages m WHERE m.id IN (SELECT value FROM json_each(?1))",
        )
        .bind(serde_json::to_string(ids)?)
        .bind(role.as_str())
        .bind(fallback.as_str())
        .fetch_all(self.reader())
        .await?;
        Ok(rows.into_iter().map(|(id, target)| (id.into(), target.map(MailboxId))).collect())
    }
}
