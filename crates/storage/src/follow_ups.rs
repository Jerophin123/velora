//! Follow-ups. One conversation has at most one open follow-up per message.

use sqlx::{FromRow, QueryBuilder, Sqlite};
use velora_domain::{
    Address, FollowUp, FollowUpId, FollowUpKind, FollowUpState, MessageId, now_ms,
};

use crate::{Database, Result, StorageError, decode, incoming::Recipients};

const COLUMNS: &str = "SELECT f.id, f.account_id, f.message_id, m.thread_id, f.kind, f.state, m.subject,
    m.from_name, m.from_email, m.recipients, m.received_at, f.due_at, f.note, f.created_at, f.resolved_at
    FROM follow_ups f JOIN messages m ON m.id = f.message_id ";

#[derive(FromRow)]
struct Row {
    id: String,
    account_id: String,
    message_id: String,
    thread_id: String,
    kind: String,
    state: String,
    subject: String,
    from_name: String,
    from_email: String,
    recipients: String,
    received_at: i64,
    due_at: i64,
    note: String,
    created_at: i64,
    resolved_at: Option<i64>,
}

impl Row {
    fn into_follow_up(self) -> Result<FollowUp> {
        let kind = decode(&self.kind, FollowUpKind::parse)?;
        let people = match kind {
            FollowUpKind::Reply => {
                let recipients: Recipients = serde_json::from_str(&self.recipients)?;
                recipients.to
            }
            FollowUpKind::Respond => vec![Address::new(self.from_name, self.from_email)],
        };
        Ok(FollowUp {
            id: self.id.into(),
            account_id: self.account_id.into(),
            message_id: self.message_id.into(),
            thread_id: self.thread_id.into(),
            kind,
            state: decode(&self.state, FollowUpState::parse)?,
            subject: self.subject,
            people,
            message_at: self.received_at,
            due_at: self.due_at,
            note: self.note,
            created_at: self.created_at,
            resolved_at: self.resolved_at,
        })
    }
}

/// A sent or received message that nobody has reacted to.
#[derive(Debug, Clone)]
pub struct Unanswered {
    pub id: MessageId,
    pub text: String,
    /// Only the person was written to.
    pub direct: bool,
}

impl Database {
    async fn follow_ups_where(
        &self,
        condition: impl FnOnce(&mut QueryBuilder<Sqlite>),
    ) -> Result<Vec<FollowUp>> {
        let mut sql = QueryBuilder::<Sqlite>::new(COLUMNS);
        condition(&mut sql);
        let rows: Vec<Row> = sql.build_query_as().fetch_all(self.reader()).await?;
        rows.into_iter().map(Row::into_follow_up).collect()
    }

    /// Open follow-ups, the next one first.
    pub async fn follow_ups_open(&self) -> Result<Vec<FollowUp>> {
        self.follow_ups_where(|sql| {
            sql.push("WHERE f.state = 'open' ORDER BY f.due_at, f.id LIMIT 1000");
        })
        .await
    }

    /// Answered and completed follow-ups, the latest first.
    pub async fn follow_ups_resolved(&self, limit: u32) -> Result<Vec<FollowUp>> {
        self.follow_ups_where(|sql| {
            sql.push("WHERE f.state IN ('answered', 'done') ORDER BY f.resolved_at DESC LIMIT ")
                .push_bind(limit);
        })
        .await
    }

    /// Follow-ups of the conversation a message belongs to.
    pub async fn follow_ups_of_conversation(&self, id: &MessageId) -> Result<Vec<FollowUp>> {
        self.follow_ups_where(|sql| {
            sql.push("WHERE f.state != 'dismissed' AND m.thread_id = (SELECT thread_id FROM messages WHERE id = ")
                .push_bind(id.as_str().to_owned())
                .push(") ORDER BY f.created_at DESC");
        })
        .await
    }

    /// Follow-ups of messages from or to an address.
    pub async fn follow_ups_with(&self, email: &str) -> Result<Vec<FollowUp>> {
        self.follow_ups_where(|sql| {
            sql.push("WHERE f.state != 'dismissed' AND (lower(m.from_email) = ")
                .push_bind(email.to_lowercase())
                .push(" OR instr(lower(m.recipients), ")
                .push_bind(format!("\"email\":\"{}\"", email.to_lowercase()))
                .push(") > 0) ORDER BY f.due_at DESC LIMIT 50");
        })
        .await
    }

    /// Asks for a follow-up on a message. An open one for the same message changes instead.
    pub async fn follow_up_set(
        &self,
        message: &MessageId,
        kind: FollowUpKind,
        due_at: i64,
        note: &str,
    ) -> Result<FollowUpId> {
        let mut tx = self.writer().begin().await?;
        let account: Option<String> =
            sqlx::query_scalar("SELECT account_id FROM messages WHERE id = ?")
                .bind(message.as_str())
                .fetch_optional(&mut *tx)
                .await?;
        let account = account.ok_or(StorageError::NotFound)?;
        sqlx::query("DELETE FROM follow_ups WHERE message_id = ? AND state = 'dismissed'")
            .bind(message.as_str())
            .execute(&mut *tx)
            .await?;
        let changed: Option<String> = sqlx::query_scalar(
            "UPDATE follow_ups SET due_at = ?2, note = ?3, kind = ?4, reminded_at = NULL
             WHERE message_id = ?1 AND state = 'open' RETURNING id",
        )
        .bind(message.as_str())
        .bind(due_at)
        .bind(note)
        .bind(kind.as_str())
        .fetch_optional(&mut *tx)
        .await?;
        let id = match changed {
            Some(id) => FollowUpId(id),
            None => {
                let id = FollowUpId::new();
                sqlx::query(
                    "INSERT INTO follow_ups (id, account_id, message_id, kind, state, due_at, note, created_at)
                     VALUES (?, ?, ?, ?, 'open', ?, ?, ?)",
                )
                .bind(id.as_str())
                .bind(account)
                .bind(message.as_str())
                .bind(kind.as_str())
                .bind(due_at)
                .bind(note)
                .bind(now_ms())
                .execute(&mut *tx)
                .await?;
                id
            }
        };
        tx.commit().await?;
        Ok(id)
    }

    /// Completes a follow-up, or opens it again.
    pub async fn follow_up_resolve(&self, id: &FollowUpId, done: bool) -> Result<()> {
        let changed = sqlx::query(
            "UPDATE follow_ups SET state = CASE WHEN ?2 THEN 'done' ELSE 'open' END,
                 resolved_at = CASE WHEN ?2 THEN ?3 END, reminded_at = CASE WHEN ?2 THEN reminded_at END
             WHERE id = ?1",
        )
        .bind(id.as_str())
        .bind(done)
        .bind(now_ms())
        .execute(self.writer())
        .await?;
        if changed.rows_affected() == 0 { Err(StorageError::NotFound) } else { Ok(()) }
    }

    pub async fn follow_up_reschedule(&self, id: &FollowUpId, due_at: i64) -> Result<()> {
        let changed = sqlx::query(
            "UPDATE follow_ups SET due_at = ?, reminded_at = NULL WHERE id = ? AND state = 'open'",
        )
        .bind(due_at)
        .bind(id.as_str())
        .execute(self.writer())
        .await?;
        if changed.rows_affected() == 0 { Err(StorageError::NotFound) } else { Ok(()) }
    }

    pub async fn follow_up_delete(&self, id: &FollowUpId) -> Result<()> {
        sqlx::query("DELETE FROM follow_ups WHERE id = ?")
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    /// Remembers that a suggestion was not wanted.
    pub async fn follow_up_dismiss(&self, message: &MessageId, kind: FollowUpKind) -> Result<()> {
        let now = now_ms();
        sqlx::query(
            "INSERT INTO follow_ups (id, account_id, message_id, kind, state, due_at, created_at, resolved_at)
             SELECT ?1, account_id, id, ?3, 'dismissed', ?4, ?4, ?4 FROM messages WHERE id = ?2
               AND NOT EXISTS (SELECT 1 FROM follow_ups f WHERE f.message_id = ?2)",
        )
        .bind(FollowUpId::new().0)
        .bind(message.as_str())
        .bind(kind.as_str())
        .bind(now)
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// Closes follow-ups whose conversation went on: someone else answered, or the person did.
    /// Automatic replies answer nothing. Returns how many were closed.
    pub async fn follow_ups_settle(&self) -> Result<u64> {
        let done = sqlx::query(
            "UPDATE follow_ups SET state = 'answered', resolved_at = ?1
             WHERE state = 'open' AND EXISTS (
                 SELECT 1 FROM messages s JOIN messages r ON r.thread_id = s.thread_id
                 WHERE s.id = follow_ups.message_id AND r.id != s.id AND r.received_at >= s.received_at
                   AND r.message_id IS NOT s.message_id AND r.automatic = 0 AND r.sorted = 1
                   AND (lower(r.from_email) IN (SELECT lower(email) FROM identities)) = (follow_ups.kind = 'respond'))",
        )
        .bind(now_ms())
        .execute(self.writer())
        .await?;
        Ok(done.rows_affected())
    }

    /// Follow-ups that became due and were not announced yet. They count as announced afterwards.
    pub async fn follow_ups_remind(&self, now: i64) -> Result<Vec<FollowUpId>> {
        let ids: Vec<String> = sqlx::query_scalar(
            "UPDATE follow_ups SET reminded_at = ?1
             WHERE state = 'open' AND due_at <= ?1 AND reminded_at IS NULL RETURNING id",
        )
        .bind(now)
        .fetch_all(self.writer())
        .await?;
        Ok(ids.into_iter().map(FollowUpId).collect())
    }

    pub async fn next_follow_up(&self) -> Result<Option<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT MIN(due_at) FROM follow_ups WHERE state = 'open' AND reminded_at IS NULL",
        )
        .fetch_one(self.reader())
        .await?)
    }

    /// The last messages of conversations, from the person (`Reply`) or to them (`Respond`), that
    /// nobody reacted to and that have no follow-up.
    pub async fn messages_unanswered(
        &self,
        kind: FollowUpKind,
        since: i64,
        until: i64,
        limit: u32,
    ) -> Result<Vec<Unanswered>> {
        let mut sql = QueryBuilder::<Sqlite>::new(
            "SELECT m.id, substr(COALESCE(b.text, m.preview), 1, 4000),
                 json_array_length(m.recipients, '$.to') = 1 AS direct
             FROM messages m LEFT JOIN message_bodies b ON b.message_id = m.id
             WHERE m.received_at >= ",
        );
        sql.push_bind(since)
            .push(" AND m.received_at <= ")
            .push_bind(until)
            .push(" AND m.snoozed_until IS NULL AND (b.crypto IS NULL OR json_extract(b.crypto, '$.encrypted') = 0) AND ");
        sql.push(match kind {
            FollowUpKind::Reply => {
                "lower(m.from_email) IN (SELECT lower(email) FROM identities)
                 AND EXISTS (SELECT 1 FROM locations l JOIN mailboxes x ON x.id = l.mailbox_id
                     WHERE l.message_id = m.id AND x.role IN ('sent', 'all'))"
            }
            FollowUpKind::Respond => {
                "m.answered = 0 AND m.automatic = 0 AND m.unsubscribes = 0
                 AND m.category IN ('people', 'work')
                 AND lower(m.from_email) NOT IN (SELECT lower(email) FROM identities)
                 AND EXISTS (SELECT 1 FROM locations l JOIN mailboxes x ON x.id = l.mailbox_id
                     WHERE l.message_id = m.id AND x.role = 'inbox')"
            }
        });
        sql.push(
            " AND NOT EXISTS (SELECT 1 FROM messages n WHERE n.thread_id = m.thread_id
                 AND (n.received_at, n.id) > (m.received_at, m.id) AND n.message_id IS NOT m.message_id)
              AND NOT EXISTS (SELECT 1 FROM follow_ups f WHERE f.message_id = m.id)
              ORDER BY m.received_at DESC LIMIT ",
        )
        .push_bind(limit);
        let rows: Vec<(String, String, bool)> =
            sql.build_query_as().fetch_all(self.reader()).await?;
        Ok(rows
            .into_iter()
            .map(|(id, text, direct)| Unanswered { id: id.into(), text, direct })
            .collect())
    }
}
