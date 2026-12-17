//! Reading messages for display.

use std::collections::HashMap;

use sqlx::{FromRow, QueryBuilder, Sqlite};
use velora_domain::{
    Address, Attachment, AttachmentId, BodyState, Category, ListCursor, ListFilter, ListRequest,
    MailView, MessageDetail, MessageId, MessagePage, MessageSummary, SearchQuery,
};

use crate::{Database, Result, StorageError, decode, incoming::Recipients};

const COLUMNS: &str = "m.id, m.account_id, m.thread_id, m.subject, m.from_name, m.from_email,
    m.recipients, m.preview, m.received_at, m.read, m.starred, m.answered, m.forwarded,
    m.has_attachments, m.snoozed_until, m.body, m.size, m.category, m.priority,
    (SELECT MIN(due_at) FROM follow_ups f WHERE f.message_id = m.id AND f.state = 'open') AS follow_up_at,
    (SELECT COUNT(DISTINCT COALESCE(t.message_id, t.id)) FROM messages t WHERE t.thread_id = m.thread_id) AS thread_count,
    (SELECT json_group_array(label_id) FROM message_labels x WHERE x.message_id = m.id) AS labels,
    (SELECT json_group_array(mailbox_id) FROM locations x WHERE x.message_id = m.id) AS mailboxes";

#[derive(FromRow)]
struct SummaryRow {
    id: String,
    account_id: String,
    thread_id: String,
    subject: String,
    from_name: String,
    from_email: String,
    recipients: String,
    preview: String,
    received_at: i64,
    read: bool,
    starred: bool,
    answered: bool,
    forwarded: bool,
    has_attachments: bool,
    snoozed_until: Option<i64>,
    body: String,
    size: i64,
    category: Option<String>,
    priority: bool,
    follow_up_at: Option<i64>,
    thread_count: u32,
    labels: String,
    mailboxes: String,
}

impl SummaryRow {
    fn into_parts(self) -> Result<(MessageSummary, Recipients, BodyState, u64)> {
        let recipients: Recipients = serde_json::from_str(&self.recipients)?;
        let summary = MessageSummary {
            id: self.id.into(),
            account_id: self.account_id.into(),
            thread_id: self.thread_id.into(),
            thread_count: self.thread_count,
            from: Address::new(self.from_name, self.from_email),
            to: recipients.to.clone(),
            subject: self.subject,
            preview: self.preview,
            received_at: self.received_at,
            read: self.read,
            starred: self.starred,
            answered: self.answered,
            forwarded: self.forwarded,
            has_attachments: self.has_attachments,
            snoozed_until: self.snoozed_until,
            labels: serde_json::from_str(&self.labels)?,
            mailbox_ids: serde_json::from_str(&self.mailboxes)?,
            category: self.category.as_deref().and_then(Category::parse),
            priority: self.priority,
            follow_up_at: self.follow_up_at,
        };
        let body = decode(&self.body, BodyState::parse)?;
        Ok((summary, recipients, body, u64::try_from(self.size).unwrap_or(0)))
    }
}

/// What rules and notifications need to know about a message.
#[derive(Debug, Clone)]
pub struct MessageFacts {
    pub from: Address,
    pub to: Vec<Address>,
    pub subject: String,
    pub text: String,
    pub read: bool,
    pub message_id: Option<String>,
    pub references: Vec<String>,
    pub file_names: Vec<String>,
    pub has_attachments: bool,
    pub size: u64,
    pub received_at: i64,
    pub category: Option<Category>,
}

impl Database {
    /// One page of a list, newest first, with one row per conversation.
    pub async fn messages_list(&self, request: &ListRequest) -> Result<MessagePage> {
        let search = SearchQuery::parse(&request.query);
        let mut sql = QueryBuilder::<Sqlite>::new("SELECT ");
        sql.push(COLUMNS).push(" FROM messages m WHERE ");
        push_scope(&mut sql, "m", &request.view, request.filter, &search);
        if let Some(after) = &request.after {
            sql.push(" AND (m.received_at, m.id) < (")
                .push_bind(after.received_at)
                .push(", ")
                .push_bind(after.id.as_str().to_owned())
                .push(")");
        }
        // Show a conversation once, as its newest message in this list.
        sql.push(
            " AND NOT EXISTS (SELECT 1 FROM messages n WHERE n.thread_id = m.thread_id
              AND (n.received_at, n.id) > (m.received_at, m.id) AND ",
        );
        push_scope(&mut sql, "n", &request.view, request.filter, &search);
        let limit = request.limit.clamp(1, 200);
        sql.push(") ORDER BY m.received_at DESC, m.id DESC LIMIT ").push_bind(limit + 1);

        let mut rows: Vec<SummaryRow> = sql.build_query_as().fetch_all(self.reader()).await?;
        let more = rows.len() > limit as usize;
        rows.truncate(limit as usize);
        let messages = rows
            .into_iter()
            .map(|row| row.into_parts().map(|(summary, ..)| summary))
            .collect::<Result<Vec<_>>>()?;
        let next = messages
            .last()
            .filter(|_| more)
            .map(|last| ListCursor { received_at: last.received_at, id: last.id.clone() });
        Ok(MessagePage { messages, next })
    }

    /// A conversation, oldest first. Copies of one message in several mailboxes count once.
    pub async fn conversation(&self, id: &MessageId) -> Result<Vec<MessageSummary>> {
        let mut sql = QueryBuilder::<Sqlite>::new("SELECT ");
        sql.push(COLUMNS)
            .push(
                " FROM messages m WHERE m.thread_id = (SELECT thread_id FROM messages WHERE id = ",
            )
            .push_bind(id.as_str().to_owned())
            .push(") ORDER BY m.received_at, m.id LIMIT 500");
        let rows: Vec<SummaryRow> = sql.build_query_as().fetch_all(self.reader()).await?;
        let duplicates: Vec<(String, String)> = sqlx::query_as(
            "SELECT id, message_id FROM messages WHERE message_id IS NOT NULL AND thread_id =
                 (SELECT thread_id FROM messages WHERE id = ?)",
        )
        .bind(id.as_str())
        .fetch_all(self.reader())
        .await?;
        let message_ids: HashMap<String, String> = duplicates.into_iter().collect();
        let selected = message_ids.get(id.as_str());
        let mut seen = std::collections::HashSet::new();
        let mut messages = Vec::new();
        for row in rows {
            let key = message_ids.get(&row.id);
            // Keep the copy that was asked for.
            if key.is_some() && key == selected && row.id != id.as_str() {
                continue;
            }
            if key.is_none_or(|key| seen.insert(key.clone())) {
                messages.push(row.into_parts()?.0);
            }
        }
        Ok(messages)
    }

    /// Messages, called `m`, that a condition describes.
    pub(crate) async fn summaries(
        &self,
        condition: impl FnOnce(&mut QueryBuilder<Sqlite>),
    ) -> Result<Vec<MessageSummary>> {
        let mut sql = QueryBuilder::<Sqlite>::new("SELECT ");
        sql.push(COLUMNS).push(" FROM messages m WHERE ");
        condition(&mut sql);
        let rows: Vec<SummaryRow> = sql.build_query_as().fetch_all(self.reader()).await?;
        rows.into_iter().map(|row| Ok(row.into_parts()?.0)).collect()
    }

    pub async fn message_summaries(&self, ids: &[MessageId]) -> Result<Vec<MessageSummary>> {
        let ids = serde_json::to_string(ids)?;
        self.summaries(|sql| {
            sql.push("m.id IN (SELECT value FROM json_each(")
                .push_bind(ids)
                .push(")) ORDER BY m.received_at DESC");
        })
        .await
    }

    /// Unread messages in the inboxes that are a priority.
    pub async fn priority_unread(&self) -> Result<u32> {
        Ok(sqlx::query_scalar(
            "SELECT COUNT(*) FROM messages m WHERE m.priority = 1 AND m.read = 0 AND m.snoozed_until IS NULL
             AND EXISTS (SELECT 1 FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id
                 WHERE l.message_id = m.id AND b.role = 'inbox')",
        )
        .fetch_one(self.reader())
        .await?)
    }

    pub async fn message(&self, id: &MessageId) -> Result<MessageDetail> {
        let mut sql = QueryBuilder::<Sqlite>::new("SELECT ");
        sql.push(COLUMNS).push(" FROM messages m WHERE m.id = ").push_bind(id.as_str().to_owned());
        let row: Option<SummaryRow> = sql.build_query_as().fetch_optional(self.reader()).await?;
        let (summary, recipients, body, size) = row.ok_or(StorageError::NotFound)?.into_parts()?;
        let content: Option<(String, bool, bool, Option<String>)> = sqlx::query_as(
            "SELECT text, html IS NOT NULL, has_remote_content, crypto FROM message_bodies WHERE message_id = ?",
        )
        .bind(id.as_str())
        .fetch_optional(self.reader())
        .await?;
        let (text, has_html, has_remote_content, crypto) = content.unwrap_or_default();
        let (category_reason, priority_reason, unsubscribes): (String, String, bool) =
            sqlx::query_as(
                "SELECT category_reason, priority_reason, unsubscribes FROM messages WHERE id = ?",
            )
            .bind(id.as_str())
            .fetch_optional(self.reader())
            .await?
            .unwrap_or_default();
        let attachments: Vec<(String, String, String, i64, bool)> = sqlx::query_as(
            "SELECT id, name, mime, size, inline FROM attachments WHERE message_id = ? ORDER BY part",
        )
        .bind(id.as_str())
        .fetch_all(self.reader())
        .await?;
        Ok(MessageDetail {
            summary,
            cc: recipients.cc,
            bcc: recipients.bcc,
            reply_to: recipients.reply_to,
            body,
            text,
            has_html,
            has_remote_content,
            attachments: attachments
                .into_iter()
                .map(|(id, name, mime, size, inline)| Attachment {
                    id: id.into(),
                    name,
                    mime,
                    size: u64::try_from(size).unwrap_or(0),
                    inline,
                })
                .collect(),
            crypto: crypto.as_deref().map(serde_json::from_str).transpose()?,
            size,
            category_reason,
            priority_reason,
            unsubscribes,
        })
    }

    /// Sanitised HTML for the message frame.
    /// Whether an older version read this message, and would read it differently now.
    pub async fn body_outdated(&self, id: &MessageId) -> Result<bool> {
        let reading: Option<i64> =
            sqlx::query_scalar("SELECT reading FROM message_bodies WHERE message_id = ?")
                .bind(id.as_str())
                .fetch_optional(self.reader())
                .await?;
        Ok(reading.is_some_and(|reading| reading < crate::incoming::READING))
    }

    pub async fn message_html(&self, id: &MessageId) -> Result<Option<String>> {
        let html: Option<Option<String>> =
            sqlx::query_scalar("SELECT html FROM message_bodies WHERE message_id = ?")
                .bind(id.as_str())
                .fetch_optional(self.reader())
                .await?;
        Ok(html.flatten())
    }

    /// The message an attachment belongs to, its part number, name and type.
    pub async fn attachment(&self, id: &AttachmentId) -> Result<(MessageId, u32, String, String)> {
        let row: Option<(String, u32, String, String)> =
            sqlx::query_as("SELECT message_id, part, name, mime FROM attachments WHERE id = ?")
                .bind(id.as_str())
                .fetch_optional(self.reader())
                .await?;
        let (message, part, name, mime) = row.ok_or(StorageError::NotFound)?;
        Ok((message.into(), part, name, mime))
    }

    /// The part number and type of an inline image.
    pub async fn inline_part(
        &self,
        id: &MessageId,
        content_id: &str,
    ) -> Result<Option<(u32, String)>> {
        Ok(sqlx::query_as(
            "SELECT part, mime FROM attachments WHERE message_id = ? AND content_id = ?",
        )
        .bind(id.as_str())
        .bind(content_id)
        .fetch_optional(self.reader())
        .await?)
    }

    pub async fn message_facts(&self, id: &MessageId) -> Result<MessageFacts> {
        #[derive(FromRow)]
        struct Row {
            from_name: String,
            from_email: String,
            recipients: String,
            subject: String,
            read: bool,
            message_id: Option<String>,
            text: Option<String>,
            has_attachments: bool,
            size: i64,
            received_at: i64,
            category: Option<String>,
            files: String,
        }
        let row: Option<Row> = sqlx::query_as(
            "SELECT m.from_name, m.from_email, m.recipients, m.subject, m.read, m.message_id, b.text,
                 m.has_attachments, m.size, m.received_at, m.category,
                 (SELECT json_group_array(name) FROM attachments x WHERE x.message_id = m.id AND x.inline = 0) AS files
             FROM messages m LEFT JOIN message_bodies b ON b.message_id = m.id WHERE m.id = ?",
        )
        .bind(id.as_str())
        .fetch_optional(self.reader())
        .await?;
        let row = row.ok_or(StorageError::NotFound)?;
        let references: Vec<String> =
            sqlx::query_scalar("SELECT reference FROM message_references WHERE message_id = ?")
                .bind(id.as_str())
                .fetch_all(self.reader())
                .await?;
        let recipients: Recipients = serde_json::from_str(&row.recipients)?;
        Ok(MessageFacts {
            from: Address::new(row.from_name, row.from_email),
            to: recipients.to.into_iter().chain(recipients.cc).collect(),
            subject: row.subject,
            text: row.text.unwrap_or_default(),
            read: row.read,
            message_id: row.message_id,
            references,
            file_names: serde_json::from_str(&row.files)?,
            has_attachments: row.has_attachments,
            size: u64::try_from(row.size).unwrap_or(0),
            received_at: row.received_at,
            category: row.category.as_deref().and_then(Category::parse),
        })
    }

    /// Where the server keeps a message.
    pub async fn message_location(
        &self,
        id: &MessageId,
    ) -> Result<Option<(velora_domain::AccountId, velora_domain::MailboxId, String)>> {
        let row: Option<(String, String, String)> = sqlx::query_as(
            "SELECT m.account_id, l.mailbox_id, l.remote_uid FROM messages m
             JOIN locations l ON l.message_id = m.id
             WHERE m.id = ? AND l.remote_uid IS NOT NULL LIMIT 1",
        )
        .bind(id.as_str())
        .fetch_optional(self.reader())
        .await?;
        Ok(row.map(|(account, mailbox, uid)| (account.into(), mailbox.into(), uid)))
    }

    pub async fn message_count(&self) -> Result<u32> {
        Ok(sqlx::query_scalar("SELECT COUNT(*) FROM messages").fetch_one(self.reader()).await?)
    }

    pub async fn mailbox_messages(&self, id: &velora_domain::MailboxId) -> Result<Vec<MessageId>> {
        let ids: Vec<String> =
            sqlx::query_scalar("SELECT message_id FROM locations WHERE mailbox_id = ?")
                .bind(id.as_str())
                .fetch_all(self.reader())
                .await?;
        Ok(ids.into_iter().map(MessageId).collect())
    }

    pub async fn mailbox_unread(&self, id: &velora_domain::MailboxId) -> Result<Vec<MessageId>> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT m.id FROM locations l JOIN messages m ON m.id = l.message_id
             WHERE l.mailbox_id = ? AND m.read = 0",
        )
        .bind(id.as_str())
        .fetch_all(self.reader())
        .await?;
        Ok(ids.into_iter().map(MessageId).collect())
    }

    pub async fn message_ids(&self) -> Result<std::collections::HashSet<String>> {
        let ids: Vec<String> =
            sqlx::query_scalar("SELECT id FROM messages").fetch_all(self.reader()).await?;
        Ok(ids.into_iter().collect())
    }
}

/// Adds the conditions that decide whether the message aliased `alias` is in the list.
fn push_scope(
    sql: &mut QueryBuilder<Sqlite>,
    alias: &'static str,
    view: &MailView,
    filter: ListFilter,
    search: &SearchQuery,
) {
    const IN_MAILBOX: &str = ".id IN (SELECT l.message_id FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id WHERE ";
    const PLACED: &str = ".id NOT IN (SELECT l.message_id FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id WHERE b.role IN ('junk', 'trash'))";
    match view {
        MailView::Unified { role } => {
            exists_location(sql, alias, "b.role = ");
            sql.push_bind(role.as_str()).push(")");
        }
        MailView::Mailbox { mailbox_id } => {
            exists_location(sql, alias, "b.id = ");
            sql.push_bind(mailbox_id.as_str().to_owned()).push(")");
        }
        MailView::Starred => {
            sql.push(alias).push(".starred = 1 AND ").push(alias).push(PLACED);
        }
        MailView::Snoozed => {
            sql.push(alias).push(".snoozed_until IS NOT NULL");
        }
        MailView::Priority => {
            sql.push(alias).push(".priority = 1 AND ");
            exists_location(sql, alias, "b.role = 'inbox')");
        }
        MailView::Category { category } => {
            sql.push(alias).push(".category = ").push_bind(category.as_str()).push(" AND ");
            exists_location(sql, alias, "b.role = 'inbox')");
        }
        MailView::Label { label_id } => {
            sql.push("EXISTS (SELECT 1 FROM message_labels x WHERE x.message_id = ")
                .push(alias)
                .push(".id AND x.label_id = ")
                .push_bind(label_id.as_str().to_owned())
                .push(")");
        }
        MailView::Everything { account_id } => {
            sql.push(alias).push(PLACED);
            if let Some(id) = account_id {
                sql.push(" AND ")
                    .push(alias)
                    .push(".account_id = ")
                    .push_bind(id.as_str().to_owned());
            }
        }
    }
    // A snoozed message is only in the Snoozed list, or where it is searched for.
    if !matches!(view, MailView::Snoozed | MailView::Everything { .. }) {
        sql.push(" AND ").push(alias).push(".snoozed_until IS NULL");
    }
    if filter == ListFilter::Unread || search.read == Some(false) {
        sql.push(" AND ").push(alias).push(".read = 0");
    }
    if search.read == Some(true) {
        sql.push(" AND ").push(alias).push(".read = 1");
    }
    if filter == ListFilter::Attachments || search.attachment {
        sql.push(" AND ").push(alias).push(".has_attachments = 1");
    }
    if let Some(starred) = search.starred {
        sql.push(" AND ").push(alias).push(".starred = ").push_bind(starred);
    }
    if let Some(after) = search.after {
        sql.push(" AND ").push(alias).push(".received_at >= ").push_bind(after);
    }
    if let Some(before) = search.before {
        sql.push(" AND ").push(alias).push(".received_at < ").push_bind(before);
    }
    if let Some(account) = &search.account {
        sql.push(" AND ")
            .push(alias)
            .push(
                ".account_id IN (SELECT id FROM accounts WHERE instr(lower(name || ' ' || email), ",
            )
            .push_bind(account.to_lowercase())
            .push(") > 0)");
    }
    if let Some(mailbox) = &search.mailbox {
        sql.push(" AND ")
            .push(alias)
            .push(IN_MAILBOX)
            .push("b.role = ")
            .push_bind(mailbox.to_lowercase())
            .push(" OR instr(lower(b.path), ")
            .push_bind(mailbox.to_lowercase())
            .push(") > 0)");
    }
    for label in &search.label {
        sql.push(" AND EXISTS (SELECT 1 FROM message_labels x JOIN labels g ON g.id = x.label_id WHERE x.message_id = ")
            .push(alias)
            .push(".id AND instr(lower(g.name), ")
            .push_bind(label.to_lowercase())
            .push(") > 0)");
    }
    for name in &search.file_name {
        sql.push(" AND EXISTS (SELECT 1 FROM attachments x WHERE x.inline = 0 AND x.message_id = ")
            .push(alias)
            .push(".id AND instr(lower(x.name), ")
            .push_bind(name.to_lowercase())
            .push(") > 0)");
    }
    if let Some(category) = search.category {
        sql.push(" AND ").push(alias).push(".category = ").push_bind(category.as_str());
    }
    if search.priority {
        sql.push(" AND ").push(alias).push(".priority = 1");
    }
    if search.snoozed {
        sql.push(" AND ").push(alias).push(".snoozed_until IS NOT NULL");
    }
    if let Some(size) = search.larger {
        sql.push(" AND ").push(alias).push(".size > ").push_bind(size);
    }
    if let Some(size) = search.smaller {
        sql.push(" AND ").push(alias).push(".size < ").push_bind(size);
    }
    if let Some(expression) = search.fts_expression() {
        sql.push(" AND ")
            .push(alias)
            .push(".rid IN (SELECT rowid FROM message_fts WHERE message_fts MATCH ")
            .push_bind(expression)
            .push(")");
    }
}

/// Correlated on purpose: the list reads newest first and stops after one page, so it should test
/// each message rather than collect a whole mailbox.
fn exists_location(sql: &mut QueryBuilder<Sqlite>, alias: &'static str, condition: &'static str) {
    sql.push("EXISTS (SELECT 1 FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id WHERE l.message_id = ")
        .push(alias)
        .push(".id AND ")
        .push(condition);
}
