//! Writing what servers report.

use std::collections::{HashMap, HashSet};

use sqlx::{FromRow, Sqlite, Transaction};
use velora_domain::{
    AccountId, Address, AttachmentId, Envelope, Flags, Mailbox, MailboxId, MailboxRole, MessageId,
    ParsedBody, RemoteMailbox, ThreadId,
};

use crate::{Database, Result, organise::correspondent_add};

#[derive(Debug, Clone)]
pub struct StoredMailbox {
    pub id: MailboxId,
    pub account_id: AccountId,
    pub remote_id: Option<String>,
    pub path: String,
    pub role: Option<MailboxRole>,
    pub sync_state: Option<String>,
}

#[derive(FromRow)]
struct MailboxRow {
    id: String,
    account_id: String,
    remote_id: Option<String>,
    path: String,
    role: Option<String>,
    sync_state: Option<String>,
}

/// Raise this when messages are read differently, so that stored ones are read again.
pub(crate) const READING: i64 = 1;

impl From<MailboxRow> for StoredMailbox {
    fn from(row: MailboxRow) -> Self {
        Self {
            id: row.id.into(),
            account_id: row.account_id.into(),
            remote_id: row.remote_id,
            path: row.path,
            role: row.role.as_deref().and_then(MailboxRole::parse),
            sync_state: row.sync_state,
        }
    }
}

/// Recipients are stored as one JSON object per message.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Recipients {
    pub to: Vec<Address>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cc: Vec<Address>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bcc: Vec<Address>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reply_to: Vec<Address>,
}

pub(crate) fn join_addresses<'a>(addresses: impl IntoIterator<Item = &'a Address>) -> String {
    let each = addresses.into_iter().map(|a| format!("{} <{}>", a.name, a.email));
    each.collect::<Vec<_>>().join(", ")
}

impl Database {
    pub async fn stored_mailboxes(&self, account: &AccountId) -> Result<Vec<StoredMailbox>> {
        let rows: Vec<MailboxRow> =
            sqlx::query_as("SELECT * FROM mailboxes WHERE account_id = ? ORDER BY path")
                .bind(account.as_str())
                .fetch_all(self.reader())
                .await?;
        Ok(rows.into_iter().map(StoredMailbox::from).collect())
    }

    pub async fn stored_mailbox(&self, id: &MailboxId) -> Result<StoredMailbox> {
        let row: Option<MailboxRow> = sqlx::query_as("SELECT * FROM mailboxes WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(self.reader())
            .await?;
        row.map(StoredMailbox::from).ok_or(crate::StorageError::NotFound)
    }

    pub async fn mailbox_with_role(
        &self,
        account: &AccountId,
        role: MailboxRole,
    ) -> Result<Option<StoredMailbox>> {
        let all = self.stored_mailboxes(account).await?;
        Ok(all.into_iter().find(|mailbox| mailbox.role == Some(role)))
    }

    /// All mailboxes with their counts, special ones first.
    pub async fn mailboxes(&self) -> Result<Vec<Mailbox>> {
        let rows: Vec<MailboxRow> = sqlx::query_as(
            "SELECT m.* FROM mailboxes m JOIN accounts a ON a.id = m.account_id
             ORDER BY a.position,
                CASE m.role WHEN 'inbox' THEN 0 WHEN 'drafts' THEN 1 WHEN 'sent' THEN 2
                    WHEN 'archive' THEN 3 WHEN 'all' THEN 4 WHEN 'junk' THEN 5 WHEN 'trash' THEN 6
                    ELSE 7 END, m.path COLLATE NOCASE",
        )
        .fetch_all(self.reader())
        .await?;
        let totals: Vec<(String, u32)> =
            sqlx::query_as("SELECT mailbox_id, COUNT(*) FROM locations GROUP BY mailbox_id")
                .fetch_all(self.reader())
                .await?;
        let unread: Vec<(String, u32)> = sqlx::query_as(
            "SELECT l.mailbox_id, COUNT(*) FROM messages m JOIN locations l ON l.message_id = m.id
             WHERE m.read = 0 AND m.snoozed_until IS NULL GROUP BY l.mailbox_id",
        )
        .fetch_all(self.reader())
        .await?;
        let totals: HashMap<_, _> = totals.into_iter().collect();
        let unread: HashMap<_, _> = unread.into_iter().collect();
        Ok(rows
            .into_iter()
            .map(|row| Mailbox {
                unread: unread.get(&row.id).copied().unwrap_or(0),
                total: totals.get(&row.id).copied().unwrap_or(0),
                name: row.path.rsplit('/').next().unwrap_or(&row.path).to_owned(),
                role: row.role.as_deref().and_then(MailboxRole::parse),
                path: row.path,
                id: row.id.into(),
                account_id: row.account_id.into(),
            })
            .collect())
    }

    /// Makes the stored list match the server. Messages that were only in a removed mailbox go with
    /// it; their identifiers are returned so that their files can be deleted.
    pub async fn mailboxes_replace(
        &self,
        account: &AccountId,
        remote: &[RemoteMailbox],
    ) -> Result<Vec<MessageId>> {
        let stored = self.stored_mailboxes(account).await?;
        let mut tx = self.writer().begin().await?;
        for mailbox in remote {
            sqlx::query(
                "INSERT INTO mailboxes (id, account_id, remote_id, path, role) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (account_id, remote_id) DO UPDATE SET path = ?4, role = ?5
                 WHERE path IS NOT ?4 OR role IS NOT ?5",
            )
            .bind(MailboxId::new().0)
            .bind(account.as_str())
            .bind(&mailbox.remote_id)
            .bind(&mailbox.path)
            .bind(mailbox.role.map(MailboxRole::as_str))
            .execute(&mut *tx)
            .await?;
        }
        let present: HashSet<&str> = remote.iter().map(|m| m.remote_id.as_str()).collect();
        let gone = stored
            .iter()
            .filter(|m| m.remote_id.as_deref().is_some_and(|id| !present.contains(id)));
        for mailbox in gone {
            sqlx::query("DELETE FROM mailboxes WHERE id = ?")
                .bind(mailbox.id.as_str())
                .execute(&mut *tx)
                .await?;
        }
        let orphans = delete_unplaced(&mut tx, account).await?;
        tx.commit().await?;
        Ok(orphans)
    }

    pub async fn mailbox_set_path(
        &self,
        id: &MailboxId,
        remote_id: &str,
        path: &str,
    ) -> Result<()> {
        sqlx::query("UPDATE mailboxes SET remote_id = ?, path = ? WHERE id = ?")
            .bind(remote_id)
            .bind(path)
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    pub async fn mailbox_set_sync_state(&self, id: &MailboxId, state: &str) -> Result<()> {
        sqlx::query("UPDATE mailboxes SET sync_state = ?1 WHERE id = ?2 AND sync_state IS NOT ?1")
            .bind(state)
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    /// Every server identifier that needs no download: stored messages, and ones whose move or
    /// deletion the server has not carried out yet.
    pub async fn known_uids(&self, mailbox: &MailboxId) -> Result<HashSet<String>> {
        let uids: Vec<String> = sqlx::query_scalar(
            "SELECT remote_uid FROM locations WHERE mailbox_id = ?1 AND remote_uid IS NOT NULL
             UNION
             SELECT remote_uid FROM pending_operations
             WHERE mailbox_id = ?1 AND remote_uid IS NOT NULL AND error IS NULL",
        )
        .bind(mailbox.as_str())
        .fetch_all(self.reader())
        .await?;
        Ok(uids.into_iter().collect())
    }

    /// Stores new messages. Returns the ones that were not known in any mailbox.
    pub async fn messages_insert(
        &self,
        account: &AccountId,
        mailbox: &MailboxId,
        messages: &[Envelope],
        run_rules: bool,
    ) -> Result<Vec<MessageId>> {
        let mut added = Vec::new();
        let own = self.identities().await?;
        let mut tx = self.writer().begin().await?;
        for message in messages {
            if adopt(&mut tx, account, mailbox, message).await? {
                continue;
            }
            let id = MessageId::new();
            let thread = find_thread(&mut tx, account, message).await?;
            let recipients = Recipients {
                to: message.to.clone(),
                cc: message.cc.clone(),
                bcc: message.bcc.clone(),
                reply_to: message.reply_to.clone(),
            };
            let rid: i64 = sqlx::query_scalar(
                "INSERT INTO messages (id, account_id, thread_id, provider_id, message_id, subject,
                    from_name, from_email, recipients, received_at, size, read, starred, answered,
                    forwarded, has_attachments, ruled, list_info, automatic)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?) RETURNING rid",
            )
            .bind(id.as_str())
            .bind(account.as_str())
            .bind(thread.as_str())
            .bind(&message.provider_id)
            .bind(&message.message_id)
            .bind(&message.subject)
            .bind(&message.from.name)
            .bind(&message.from.email)
            .bind(serde_json::to_string(&recipients)?)
            .bind(message.received_at)
            .bind(i64::try_from(message.size).unwrap_or(i64::MAX))
            .bind(message.flags.read)
            .bind(message.flags.starred)
            .bind(message.flags.answered)
            .bind(message.flags.forwarded)
            .bind(message.has_attachments)
            .bind(!run_rules)
            .bind(serde_json::to_string(&message.list)?)
            .bind(message.list.automatic)
            .fetch_one(&mut *tx)
            .await?;
            add_location(&mut tx, &id, mailbox, Some(&message.remote_uid), message.received_at)
                .await?;
            for reference in &message.references {
                sqlx::query("INSERT OR IGNORE INTO message_references VALUES (?, ?, ?)")
                    .bind(account.as_str())
                    .bind(reference)
                    .bind(id.as_str())
                    .execute(&mut *tx)
                    .await?;
            }
            sqlx::query(
                "INSERT INTO message_fts (rowid, subject, sender, recipients, body) VALUES (?, ?, ?, ?, '')",
            )
            .bind(rid)
            .bind(&message.subject)
            .bind(join_addresses([&message.from]))
            .bind(join_addresses(message.to.iter().chain(&message.cc).chain(&message.bcc)))
            .execute(&mut *tx)
            .await?;
            apply_labels(&mut tx, &id, &message.flags.keywords).await?;
            if own.iter().any(|known| known.email.eq_ignore_ascii_case(&message.from.email)) {
                let people = message.to.iter().chain(&message.cc).chain(&message.bcc);
                for person in people {
                    correspondent_add(&mut tx, person, message.received_at).await?;
                }
            }
            added.push(id);
        }
        tx.commit().await?;
        Ok(added)
    }

    /// Overwrites flags with the server's, except where a local change is still on its way there.
    pub async fn flags_apply(
        &self,
        mailbox: &MailboxId,
        changes: &[(String, Flags)],
    ) -> Result<usize> {
        let mut changed = 0;
        let mut tx = self.writer().begin().await?;
        for (uid, flags) in changes {
            let id: Option<String> = sqlx::query_scalar(
                "SELECT message_id FROM locations WHERE mailbox_id = ?1 AND remote_uid = ?2
                 AND NOT EXISTS (SELECT 1 FROM pending_operations p
                                 WHERE p.message_id = locations.message_id AND p.error IS NULL)",
            )
            .bind(mailbox.as_str())
            .bind(uid)
            .fetch_optional(&mut *tx)
            .await?;
            let Some(id) = id.map(MessageId) else { continue };
            let done = sqlx::query(
                "UPDATE messages SET read = ?2, starred = ?3, answered = ?4, forwarded = ?5
                 WHERE id = ?1 AND (read, starred, answered, forwarded) IS NOT (?2, ?3, ?4, ?5)",
            )
            .bind(id.as_str())
            .bind(flags.read)
            .bind(flags.starred)
            .bind(flags.answered)
            .bind(flags.forwarded)
            .execute(&mut *tx)
            .await?;
            let relabelled = apply_labels(&mut tx, &id, &flags.keywords).await?;
            changed += usize::from(done.rows_affected() > 0 || relabelled);
        }
        tx.commit().await?;
        Ok(changed)
    }

    /// Forgets messages that left a mailbox. Returns those that are now gone altogether.
    pub async fn locations_remove(
        &self,
        account: &AccountId,
        mailbox: &MailboxId,
        uids: &[String],
    ) -> Result<Vec<MessageId>> {
        if uids.is_empty() {
            return Ok(Vec::new());
        }
        let mut tx = self.writer().begin().await?;
        for uid in uids {
            sqlx::query("DELETE FROM locations WHERE mailbox_id = ? AND remote_uid = ?")
                .bind(mailbox.as_str())
                .bind(uid)
                .execute(&mut *tx)
                .await?;
        }
        let gone = delete_unplaced(&mut tx, account).await?;
        tx.commit().await?;
        Ok(gone)
    }

    /// Forgets every server identifier in a mailbox, because the server started numbering afresh.
    /// Messages are recognised by their Message-ID when the mailbox is read again.
    pub async fn mailbox_forget_uids(&self, mailbox: &MailboxId) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        for statement in [
            "UPDATE locations SET remote_uid = NULL WHERE mailbox_id = ?",
            "UPDATE pending_operations SET remote_uid = NULL WHERE mailbox_id = ? AND error IS NULL",
            "UPDATE mailboxes SET sync_state = NULL WHERE id = ?",
        ] {
            sqlx::query(statement).bind(mailbox.as_str()).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// After a mailbox has been read completely, forgets messages expected in it that the server
    /// does not have.
    pub async fn locations_settle(
        &self,
        account: &AccountId,
        mailbox: &MailboxId,
    ) -> Result<Vec<MessageId>> {
        let mut tx = self.writer().begin().await?;
        sqlx::query(
            "DELETE FROM locations WHERE mailbox_id = ?1 AND remote_uid IS NULL
             AND NOT EXISTS (SELECT 1 FROM pending_operations p WHERE p.message_id = locations.message_id)",
        )
        .bind(mailbox.as_str())
        .execute(&mut *tx)
        .await?;
        let gone = delete_unplaced(&mut tx, account).await?;
        tx.commit().await?;
        Ok(gone)
    }

    /// Messages without a stored body: those received after `since`, newest first.
    pub async fn bodies_missing(
        &self,
        account: &AccountId,
        since: i64,
        max_size: u64,
        limit: u32,
    ) -> Result<Vec<(MessageId, MailboxId, String)>> {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT m.id, l.mailbox_id, l.remote_uid FROM messages m
             JOIN locations l ON l.message_id = m.id AND l.remote_uid IS NOT NULL
             WHERE m.account_id = ? AND m.body = 'missing' AND m.received_at >= ? AND m.size <= ?
             GROUP BY m.id ORDER BY m.received_at DESC LIMIT ?",
        )
        .bind(account.as_str())
        .bind(since)
        .bind(i64::try_from(max_size).unwrap_or(i64::MAX))
        .bind(limit)
        .fetch_all(self.reader())
        .await?;
        Ok(rows.into_iter().map(|(m, b, uid)| (m.into(), b.into(), uid)).collect())
    }

    /// Stores a parsed body and indexes it for search.
    pub async fn body_save(&self, id: &MessageId, body: &ParsedBody) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        let row: Option<(i64, String, String, String, String)> = sqlx::query_as(
            "UPDATE messages SET body = 'present', preview = ?2, has_attachments = ?3,
                sorted = CASE WHEN list_info IS NULL THEN 0 ELSE sorted END WHERE id = ?1
             RETURNING rid, subject, from_name, from_email, recipients",
        )
        .bind(id.as_str())
        .bind(&body.preview)
        .bind(body.attachments.iter().any(|attachment| !attachment.inline))
        .fetch_optional(&mut *tx)
        .await?;
        // Deleted while it was downloading.
        let Some((rid, subject, from_name, from_email, recipients)) = row else { return Ok(()) };
        sqlx::query(
            "INSERT OR REPLACE INTO message_bodies (message_id, text, html, has_remote_content, crypto, reading)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(id.as_str())
        .bind(&body.text)
        .bind(&body.html)
        .bind(body.has_remote_content)
        .bind(body.crypto.as_ref().map(serde_json::to_string).transpose()?)
        .bind(READING)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM attachments WHERE message_id = ?")
            .bind(id.as_str())
            .execute(&mut *tx)
            .await?;
        for attachment in &body.attachments {
            sqlx::query(
                "INSERT INTO attachments (id, message_id, part, name, mime, size, content_id, inline)
                 VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
            )
            .bind(AttachmentId::new().0)
            .bind(id.as_str())
            .bind(attachment.part)
            .bind(&attachment.name)
            .bind(&attachment.mime)
            .bind(i64::try_from(attachment.size).unwrap_or(i64::MAX))
            .bind(&attachment.content_id)
            .bind(attachment.inline)
            .execute(&mut *tx)
            .await?;
        }
        let recipients: Recipients = serde_json::from_str(&recipients)?;
        let people = recipients.to.iter().chain(&recipients.cc).chain(&recipients.bcc);
        sqlx::query("DELETE FROM message_fts WHERE rowid = ?").bind(rid).execute(&mut *tx).await?;
        // Decrypted text is never written to the index.
        let secret = body.crypto.as_ref().is_some_and(|crypto| crypto.encrypted);
        sqlx::query(
            "INSERT INTO message_fts (rowid, subject, sender, recipients, body) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(rid)
        .bind(subject)
        .bind(format!("{from_name} <{from_email}>"))
        .bind(join_addresses(people))
        .bind(if secret { "" } else { &body.text })
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Records POP3 messages as downloaded.
    pub async fn pop3_mark_seen(
        &self,
        account: &AccountId,
        uidls: &[String],
        at: i64,
    ) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        for uidl in uidls {
            sqlx::query(
                "INSERT OR IGNORE INTO pop3_seen (account_id, uidl, seen_at) VALUES (?, ?, ?)",
            )
            .bind(account.as_str())
            .bind(uidl)
            .bind(at)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Downloaded POP3 messages and when each was first seen.
    pub async fn pop3_seen(&self, account: &AccountId) -> Result<HashMap<String, i64>> {
        let rows: Vec<(String, i64)> =
            sqlx::query_as("SELECT uidl, seen_at FROM pop3_seen WHERE account_id = ?")
                .bind(account.as_str())
                .fetch_all(self.reader())
                .await?;
        Ok(rows.into_iter().collect())
    }

    /// Drops records of messages that have left the POP3 server.
    pub async fn pop3_forget(&self, account: &AccountId, uidls: &[String]) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        for uidl in uidls {
            sqlx::query("DELETE FROM pop3_seen WHERE account_id = ? AND uidl = ?")
                .bind(account.as_str())
                .bind(uidl)
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

pub(crate) async fn add_location(
    tx: &mut Transaction<'_, Sqlite>,
    message: &MessageId,
    mailbox: &MailboxId,
    uid: Option<&str>,
    received_at: i64,
) -> Result<()> {
    sqlx::query(
        "INSERT OR IGNORE INTO locations (message_id, mailbox_id, remote_uid, received_at)
         VALUES (?, ?, ?, ?)",
    )
    .bind(message.as_str())
    .bind(mailbox.as_str())
    .bind(uid)
    .bind(received_at)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Recognises a message that is already stored: either the provider says so, or it is the result of
/// a local move or copy whose new identifier was not known yet.
async fn adopt(
    tx: &mut Transaction<'_, Sqlite>,
    account: &AccountId,
    mailbox: &MailboxId,
    message: &Envelope,
) -> Result<bool> {
    if let Some(provider_id) = &message.provider_id {
        let existing: Option<String> =
            sqlx::query_scalar("SELECT id FROM messages WHERE account_id = ? AND provider_id = ?")
                .bind(account.as_str())
                .bind(provider_id)
                .fetch_optional(&mut **tx)
                .await?;
        if let Some(id) = existing.map(MessageId) {
            let filled = sqlx::query(
                "UPDATE locations SET remote_uid = ? WHERE message_id = ? AND mailbox_id = ? AND remote_uid IS NULL",
            )
            .bind(&message.remote_uid)
            .bind(id.as_str())
            .bind(mailbox.as_str())
            .execute(&mut **tx)
            .await?;
            // The same message can be in several mailboxes, but only once in each.
            if filled.rows_affected() == 0 {
                add_location(tx, &id, mailbox, Some(&message.remote_uid), message.received_at)
                    .await?;
            }
            return Ok(true);
        }
    }
    let Some(message_id) = &message.message_id else { return Ok(false) };
    let filled = sqlx::query(
        "UPDATE locations SET remote_uid = ?1 WHERE id = (
             SELECT l.id FROM locations l JOIN messages m ON m.id = l.message_id
             WHERE l.mailbox_id = ?2 AND l.remote_uid IS NULL AND m.account_id = ?3 AND m.message_id = ?4
             LIMIT 1)",
    )
    .bind(&message.remote_uid)
    .bind(mailbox.as_str())
    .bind(account.as_str())
    .bind(message_id)
    .execute(&mut **tx)
    .await?;
    if filled.rows_affected() > 0 {
        sqlx::query(
            "UPDATE OR IGNORE messages SET provider_id = ?1 WHERE provider_id IS NULL AND ?1 IS NOT NULL
             AND id = (SELECT message_id FROM locations WHERE mailbox_id = ?2 AND remote_uid = ?3)",
        )
        .bind(&message.provider_id)
        .bind(mailbox.as_str())
        .bind(&message.remote_uid)
        .execute(&mut **tx)
        .await?;
        return Ok(true);
    }
    // Moved twice: it has left this mailbox locally, but the second move still needs the identifier.
    let resolved = sqlx::query(
        "UPDATE pending_operations SET remote_uid = ?1 WHERE id = (
             SELECT p.id FROM pending_operations p JOIN messages m ON m.id = p.message_id
             WHERE p.mailbox_id = ?2 AND p.remote_uid IS NULL AND m.account_id = ?3 AND m.message_id = ?4
             ORDER BY p.id LIMIT 1)",
    )
    .bind(&message.remote_uid)
    .bind(mailbox.as_str())
    .bind(account.as_str())
    .bind(message_id)
    .execute(&mut **tx)
    .await?;
    Ok(resolved.rows_affected() > 0)
}

/// Finds the conversation a message belongs to, joining separate ones that it connects.
async fn find_thread(
    tx: &mut Transaction<'_, Sqlite>,
    account: &AccountId,
    message: &Envelope,
) -> Result<ThreadId> {
    let mut threads: Vec<String> = Vec::new();
    for reference in &message.references {
        let found: Vec<String> = sqlx::query_scalar(
            "SELECT thread_id FROM messages WHERE account_id = ?1 AND message_id = ?2
             UNION
             SELECT m.thread_id FROM message_references r JOIN messages m ON m.id = r.message_id
             WHERE r.account_id = ?1 AND r.reference = ?2",
        )
        .bind(account.as_str())
        .bind(reference)
        .fetch_all(&mut **tx)
        .await?;
        threads.extend(found);
    }
    if let Some(message_id) = &message.message_id {
        // Replies that arrived first, and copies in other mailboxes.
        let found: Vec<String> = sqlx::query_scalar(
            "SELECT m.thread_id FROM message_references r JOIN messages m ON m.id = r.message_id
             WHERE r.account_id = ?1 AND r.reference = ?2
             UNION
             SELECT thread_id FROM messages WHERE account_id = ?1 AND message_id = ?2",
        )
        .bind(account.as_str())
        .bind(message_id)
        .fetch_all(&mut **tx)
        .await?;
        threads.extend(found);
    }
    threads.sort_unstable();
    threads.dedup();
    let Some((first, rest)) = threads.split_first() else { return Ok(ThreadId::new()) };
    for other in rest {
        sqlx::query("UPDATE messages SET thread_id = ? WHERE thread_id = ?")
            .bind(first)
            .bind(other)
            .execute(&mut **tx)
            .await?;
    }
    Ok(ThreadId(first.clone()))
}

/// Deletes messages that are in no mailbox, except those the journal still has to find.
pub(crate) async fn delete_unplaced(
    tx: &mut Transaction<'_, Sqlite>,
    account: &AccountId,
) -> Result<Vec<MessageId>> {
    let gone: Vec<String> = sqlx::query_scalar(
        "DELETE FROM messages WHERE account_id = ?
         AND NOT EXISTS (SELECT 1 FROM locations l WHERE l.message_id = messages.id)
         AND NOT EXISTS (SELECT 1 FROM pending_operations p WHERE p.message_id = messages.id
             AND p.mailbox_id IS NOT NULL AND p.remote_uid IS NULL AND p.error IS NULL)
         RETURNING id",
    )
    .bind(account.as_str())
    .fetch_all(&mut **tx)
    .await?;
    Ok(gone.into_iter().map(MessageId).collect())
}

/// Sets a message's labels from its server keywords. Keywords without a label are ignored, and
/// labels stay as they are when the server does not store keywords.
async fn apply_labels(
    tx: &mut Transaction<'_, Sqlite>,
    id: &MessageId,
    keywords: &Option<Vec<String>>,
) -> Result<bool> {
    let Some(keywords) = keywords else { return Ok(false) };
    let keywords = serde_json::to_string(keywords)?;
    let removed = sqlx::query(
        "DELETE FROM message_labels WHERE message_id = ?1 AND label_id NOT IN (
             SELECT l.id FROM labels l JOIN json_each(?2) k ON lower(k.value) = l.keyword)",
    )
    .bind(id.as_str())
    .bind(&keywords)
    .execute(&mut **tx)
    .await?;
    let added = sqlx::query(
        "INSERT OR IGNORE INTO message_labels (message_id, label_id)
         SELECT ?1, l.id FROM labels l JOIN json_each(?2) k ON lower(k.value) = l.keyword",
    )
    .bind(id.as_str())
    .bind(&keywords)
    .execute(&mut **tx)
    .await?;
    Ok(removed.rows_affected() + added.rows_affected() > 0)
}
