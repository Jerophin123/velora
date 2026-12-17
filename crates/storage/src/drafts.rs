use sqlx::FromRow;
use velora_domain::{
    AccountId, AttachmentId, ComposeKind, Draft, DraftAttachment, DraftId, DraftState, now_ms,
};

use crate::{Database, Result, StorageError, decode};

#[derive(FromRow)]
struct DraftRow {
    id: String,
    account_id: String,
    kind: String,
    source_id: Option<String>,
    content: String,
    state: String,
    error: Option<String>,
    send_at: Option<i64>,
    updated_at: i64,
}

impl Database {
    /// Stores a draft that is being written. Never touches one that is on its way out.
    pub async fn draft_save(&self, draft: &Draft) -> Result<()> {
        let done = sqlx::query(
            "INSERT INTO drafts (id, account_id, kind, source_id, content, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT (id) DO UPDATE SET account_id = ?2, content = ?5, updated_at = ?6,
                 state = 'editing', error = NULL, attempts = 0, send_at = NULL
             WHERE state IN ('editing', 'failed', 'uncertain')",
        )
        .bind(draft.id.as_str())
        .bind(draft.account_id.as_str())
        .bind(draft.kind.as_str())
        .bind(draft.source_id.as_ref().map(|id| id.as_str()))
        .bind(serde_json::to_string(&draft.content)?)
        .bind(now_ms())
        .execute(self.writer())
        .await?;
        if done.rows_affected() == 0 { Err(StorageError::Busy) } else { Ok(()) }
    }

    pub async fn drafts(&self) -> Result<Vec<Draft>> {
        let rows: Vec<DraftRow> =
            sqlx::query_as("SELECT * FROM drafts ORDER BY updated_at DESC LIMIT 500")
                .fetch_all(self.reader())
                .await?;
        let mut drafts = Vec::with_capacity(rows.len());
        for row in rows {
            let attachments: Vec<(String, String, String, i64)> = sqlx::query_as(
                "SELECT id, name, mime, size FROM draft_attachments WHERE draft_id = ? ORDER BY id",
            )
            .bind(&row.id)
            .fetch_all(self.reader())
            .await?;
            drafts.push(Draft {
                id: row.id.into(),
                account_id: row.account_id.into(),
                kind: decode(&row.kind, ComposeKind::parse)?,
                source_id: row.source_id.map(Into::into),
                content: serde_json::from_str(&row.content)?,
                attachments: attachments
                    .into_iter()
                    .map(|(id, name, mime, size)| DraftAttachment {
                        id: id.into(),
                        name,
                        mime,
                        size: u64::try_from(size).unwrap_or(0),
                    })
                    .collect(),
                state: decode(&row.state, DraftState::parse)?,
                error: row.error,
                send_at: row.send_at,
                updated_at: row.updated_at,
            });
        }
        Ok(drafts)
    }

    pub async fn draft(&self, id: &DraftId) -> Result<Draft> {
        let drafts = self.drafts().await?;
        drafts.into_iter().find(|draft| draft.id == *id).ok_or(StorageError::NotFound)
    }

    /// Deletes a draft, unless it is being sent this moment. Returns its attachments.
    pub async fn draft_delete(&self, id: &DraftId) -> Result<Vec<AttachmentId>> {
        let mut tx = self.writer().begin().await?;
        let attachments: Vec<String> =
            sqlx::query_scalar("SELECT id FROM draft_attachments WHERE draft_id = ?")
                .bind(id.as_str())
                .fetch_all(&mut *tx)
                .await?;
        let done = sqlx::query("DELETE FROM drafts WHERE id = ? AND state <> 'sending'")
            .bind(id.as_str())
            .execute(&mut *tx)
            .await?;
        if done.rows_affected() == 0 {
            return Err(StorageError::Busy);
        }
        tx.commit().await?;
        Ok(attachments.into_iter().map(AttachmentId).collect())
    }

    pub async fn draft_attachment_add(
        &self,
        draft: &DraftId,
        file: &DraftAttachment,
    ) -> Result<()> {
        sqlx::query(
            "INSERT INTO draft_attachments (id, draft_id, name, mime, size) VALUES (?, ?, ?, ?, ?)",
        )
        .bind(file.id.as_str())
        .bind(draft.as_str())
        .bind(&file.name)
        .bind(&file.mime)
        .bind(i64::try_from(file.size).unwrap_or(i64::MAX))
        .execute(self.writer())
        .await?;
        Ok(())
    }

    pub async fn draft_attachment_remove(&self, id: &AttachmentId) -> Result<()> {
        sqlx::query("DELETE FROM draft_attachments WHERE id = ?")
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    /// Puts a draft in the outbox, or takes it back out while it has not been sent.
    pub async fn draft_queue(&self, id: &DraftId, send_at: Option<i64>) -> Result<()> {
        let statement = if send_at.is_some() {
            "UPDATE drafts SET state = 'queued', send_at = ?2, error = NULL, attempts = 0
             WHERE id = ?1 AND state <> 'sending'"
        } else {
            "UPDATE drafts SET state = 'editing', send_at = ?2 WHERE id = ?1 AND state = 'queued'"
        };
        let done =
            sqlx::query(statement).bind(id.as_str()).bind(send_at).execute(self.writer()).await?;
        if done.rows_affected() == 0 { Err(StorageError::Busy) } else { Ok(()) }
    }

    /// Claims the next due message of an account for sending, with how often it was tried before.
    pub async fn outbox_claim(
        &self,
        account: &AccountId,
        now: i64,
    ) -> Result<Option<(DraftId, u32)>> {
        // This must be on the disk before the server sees the message. Otherwise a power failure
        // could undo it, and the message would be sent twice.
        let mut writer = self.writer().acquire().await?;
        sqlx::query("PRAGMA synchronous = FULL").execute(&mut *writer).await?;
        let row: Option<(String, u32)> = sqlx::query_as(
            "UPDATE drafts SET state = 'sending', attempts = attempts + 1 WHERE id = (
                 SELECT id FROM drafts WHERE account_id = ? AND state = 'queued' AND send_at <= ?
                 ORDER BY send_at LIMIT 1) RETURNING id, attempts",
        )
        .bind(account.as_str())
        .bind(now)
        .fetch_optional(&mut *writer)
        .await?;
        sqlx::query("PRAGMA synchronous = NORMAL").execute(&mut *writer).await?;
        Ok(row.map(|(id, attempts)| (id.into(), attempts)))
    }

    pub async fn outbox_next(&self, account: &AccountId) -> Result<Option<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT MIN(send_at) FROM drafts WHERE account_id = ? AND state = 'queued'",
        )
        .bind(account.as_str())
        .fetch_one(self.reader())
        .await?)
    }

    /// Records the outcome of an attempt that did not succeed.
    pub async fn outbox_settle(
        &self,
        id: &DraftId,
        state: DraftState,
        error: &str,
        retry_at: Option<i64>,
    ) -> Result<()> {
        sqlx::query("UPDATE drafts SET state = ?, error = ?, send_at = ? WHERE id = ? AND state = 'sending'")
            .bind(state.as_str())
            .bind(error)
            .bind(retry_at)
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    /// Removes a message that was accepted by the server.
    pub async fn outbox_sent(&self, id: &DraftId) -> Result<()> {
        sqlx::query("DELETE FROM drafts WHERE id = ? AND state = 'sending'")
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    /// After a crash nobody knows whether a message that was being sent went out, so the person
    /// decides.
    pub async fn outbox_recover(&self) -> Result<u64> {
        let done = sqlx::query(
            "UPDATE drafts SET state = 'uncertain', send_at = NULL,
                 error = 'VELORA closed while this message was being sent.' WHERE state = 'sending'",
        )
        .execute(self.writer())
        .await?;
        Ok(done.rows_affected())
    }
}
