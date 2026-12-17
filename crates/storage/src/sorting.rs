//! Categories and priority: the evidence they are decided on, the results, and what the person said
//! about senders.

use sqlx::FromRow;
use velora_domain::{
    AccountId, Address, Category, Classification, Evidence, InboxKind, ListInfo, MailboxId,
    MessageId, Newsletter, SenderPreference, now_ms,
};

use crate::{Database, Result, decode, incoming::Recipients};

const DAY_MS: i64 = 86_400_000;

/// A message whose category is not decided yet.
#[derive(Debug, Clone)]
pub struct Unsorted {
    pub id: MessageId,
    pub evidence: Evidence,
    /// The headers were never read for this, because an older version stored the message.
    pub unread_headers: bool,
    /// The message file is here, so that the headers can be read from it.
    pub downloaded: bool,
    /// Set if the person wrote the message.
    pub sent_to: Option<Vec<Address>>,
}

#[derive(FromRow)]
struct UnsortedRow {
    id: String,
    from_name: String,
    from_email: String,
    subject: String,
    recipients: String,
    list_info: Option<String>,
    body: String,
    own_email: String,
    own: bool,
    is_contact: bool,
    written_to: u32,
    own_conversation: bool,
    in_junk: bool,
    category: Option<String>,
    priority: Option<bool>,
    preferred: bool,
    not_spam: bool,
}

/// The decision about one message. Without a classification, the person wrote it.
pub struct Sorted {
    pub id: MessageId,
    /// `None` if the headers could not be read yet. The message is sorted again when they are.
    pub list: Option<ListInfo>,
    pub classification: Option<Classification>,
}

impl Database {
    /// Messages whose category has to be decided, newest first.
    pub async fn messages_unsorted(&self, limit: u32) -> Result<Vec<Unsorted>> {
        let rows: Vec<UnsortedRow> = sqlx::query_as(
            "SELECT m.id, m.from_name, m.from_email, m.subject, m.recipients, m.list_info, m.body,
                a.email AS own_email,
                EXISTS (SELECT 1 FROM identities i WHERE lower(i.email) = lower(m.from_email)) AS own,
                EXISTS (SELECT 1 FROM contact_emails c WHERE c.email = m.from_email) AS is_contact,
                COALESCE((SELECT uses FROM correspondents c WHERE c.email = m.from_email), 0) AS written_to,
                EXISTS (SELECT 1 FROM messages t WHERE t.thread_id = m.thread_id AND t.received_at < m.received_at
                    AND lower(t.from_email) IN (SELECT lower(email) FROM identities)) AS own_conversation,
                EXISTS (SELECT 1 FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id
                    WHERE l.message_id = m.id AND b.role = 'junk') AS in_junk,
                p.category, p.priority, p.email IS NOT NULL AS preferred, COALESCE(p.not_spam, 0) AS not_spam
             FROM messages m JOIN accounts a ON a.id = m.account_id
             LEFT JOIN sender_preferences p ON p.email = m.from_email
             WHERE m.sorted = 0 ORDER BY m.received_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(self.reader())
        .await?;
        rows.into_iter()
            .map(|row| {
                let list = row.list_info.as_deref().map(serde_json::from_str).transpose()?;
                let recipients: Recipients = serde_json::from_str(&row.recipients)?;
                let everyone = recipients.to.into_iter().chain(recipients.cc).chain(recipients.bcc);
                Ok(Unsorted {
                    id: row.id.into(),
                    unread_headers: list.is_none(),
                    downloaded: row.body == "present",
                    sent_to: row.own.then(|| everyone.collect()),
                    evidence: Evidence {
                        preference: row.preferred.then(|| SenderPreference {
                            email: row.from_email.clone(),
                            category: row.category.as_deref().and_then(Category::parse),
                            priority: row.priority,
                            not_spam: row.not_spam,
                        }),
                        from: Address::new(row.from_name, row.from_email),
                        subject: row.subject,
                        list: list.unwrap_or_default(),
                        own_email: row.own_email,
                        is_contact: row.is_contact,
                        written_to: row.written_to,
                        own_conversation: row.own_conversation,
                        in_junk: row.in_junk,
                    },
                })
            })
            .collect()
    }

    /// Stores decisions. What a rule decided stays.
    pub async fn sorting_save(&self, sorted: &[Sorted]) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        for message in sorted {
            let decided = message.classification.as_ref();
            let list = message.list.as_ref();
            sqlx::query(
                "UPDATE messages SET sorted = (?2 IS NOT NULL OR list_info IS NULL),
                    list_info = COALESCE(?2, list_info),
                    automatic = CASE WHEN ?2 IS NULL THEN automatic ELSE ?3 END,
                    unsubscribes = CASE WHEN ?2 IS NULL THEN unsubscribes ELSE ?4 END,
                    category = CASE WHEN fixed & 1 THEN category ELSE ?5 END,
                    category_reason = CASE WHEN fixed & 1 THEN category_reason ELSE ?6 END,
                    priority = CASE WHEN fixed & 2 THEN priority ELSE ?7 END,
                    priority_reason = CASE WHEN fixed & 2 THEN priority_reason ELSE ?8 END
                 WHERE id = ?1",
            )
            .bind(message.id.as_str())
            .bind(list.map(serde_json::to_string).transpose()?)
            .bind(list.is_some_and(|list| list.automatic))
            .bind(list.is_some_and(|list| !list.unsubscribe.is_empty()))
            .bind(decided.map(|d| d.category.as_str()))
            .bind(decided.map_or("", |d| &d.category_reason))
            .bind(decided.is_some_and(|d| d.priority))
            .bind(decided.map_or("", |d| &d.priority_reason))
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Has messages sorted again that went into a spam mailbox or left it, here or elsewhere.
    pub async fn sorting_follow_junk(&self) -> Result<()> {
        const IN_JUNK: &str = "IN (SELECT l.message_id FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id WHERE b.role = 'junk')";
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE messages SET sorted = 0 WHERE fixed & 1 = 0 AND sorted = 1 AND (
                (id {IN_JUNK} AND category <> 'spam')
                OR (category = 'spam' AND category_reason = ? AND id NOT {IN_JUNK}))"
        )))
        .bind(velora_domain::IN_JUNK_REASON)
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// Messages that are not downloaded and whose headers were never read for sorting, newest first.
    pub async fn headers_missing(
        &self,
        account: &AccountId,
        limit: u32,
    ) -> Result<Vec<(MessageId, MailboxId, String)>> {
        let rows: Vec<(String, String, String)> = sqlx::query_as(
            "SELECT m.id, l.mailbox_id, l.remote_uid FROM messages m
             JOIN locations l ON l.message_id = m.id AND l.remote_uid IS NOT NULL
             WHERE m.account_id = ? AND m.list_info IS NULL AND m.body = 'missing'
             GROUP BY m.id ORDER BY m.received_at DESC LIMIT ?",
        )
        .bind(account.as_str())
        .bind(limit)
        .fetch_all(self.reader())
        .await?;
        Ok(rows.into_iter().map(|(m, b, uid)| (m.into(), b.into(), uid)).collect())
    }

    /// Stores headers that were read later, and has the messages sorted again.
    pub async fn headers_save(&self, lists: &[(MessageId, ListInfo)]) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        for (id, list) in lists {
            sqlx::query(
                "UPDATE messages SET list_info = ?, automatic = ?, sorted = 0 WHERE id = ?",
            )
            .bind(serde_json::to_string(list)?)
            .bind(list.automatic)
            .bind(id.as_str())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// How many messages of each kind are in the inboxes.
    pub async fn inbox_kinds(&self) -> Result<Vec<InboxKind>> {
        let rows: Vec<(String, u32, u32)> = sqlx::query_as(
            "SELECT m.category, COUNT(*), SUM(m.read = 0) FROM messages m
             WHERE m.category IS NOT NULL AND m.snoozed_until IS NULL
               AND m.id IN (SELECT l.message_id FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id
                   WHERE b.role = 'inbox')
             GROUP BY m.category",
        )
        .fetch_all(self.reader())
        .await?;
        rows.into_iter()
            .map(|(category, total, unread)| {
                Ok(InboxKind { category: decode(&category, Category::parse)?, total, unread })
            })
            .collect()
    }

    /// Has the messages of these senders sorted again, or all messages.
    pub async fn sorting_reset(&self, senders: Option<&[String]>) -> Result<()> {
        match senders {
            Some(senders) => {
                let senders: Vec<String> = senders.iter().map(|s| s.to_lowercase()).collect();
                sqlx::query(
                    "UPDATE messages SET sorted = 0 WHERE lower(from_email) IN (SELECT value FROM json_each(?))",
                )
                .bind(serde_json::to_string(&senders)?)
                .execute(self.writer())
                .await?;
            }
            None => {
                sqlx::query("UPDATE messages SET sorted = 0").execute(self.writer()).await?;
            }
        }
        Ok(())
    }

    /// Records a category that a rule chose.
    pub async fn category_fix(
        &self,
        id: &MessageId,
        category: Category,
        reason: &str,
    ) -> Result<()> {
        sqlx::query(
            "UPDATE messages SET category = ?2, category_reason = ?3, fixed = fixed | 1 WHERE id = ?1",
        )
        .bind(id.as_str())
        .bind(category.as_str())
        .bind(reason)
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// Records a priority that a rule chose.
    pub async fn priority_fix(&self, id: &MessageId, on: bool, reason: &str) -> Result<()> {
        sqlx::query(
            "UPDATE messages SET priority = ?2, priority_reason = ?3, fixed = fixed | 2 WHERE id = ?1",
        )
        .bind(id.as_str())
        .bind(on)
        .bind(if on { reason } else { "" })
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// What the person decided about senders, newest decision first.
    pub async fn sender_preferences(&self) -> Result<Vec<SenderPreference>> {
        let rows: Vec<(String, Option<String>, Option<bool>, bool)> = sqlx::query_as(
            "SELECT email, category, priority, not_spam FROM sender_preferences ORDER BY set_at DESC",
        )
        .fetch_all(self.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(|(email, category, priority, not_spam)| SenderPreference {
                email,
                category: category.as_deref().and_then(Category::parse),
                priority,
                not_spam,
            })
            .collect())
    }

    /// Stores a decision about a sender and has their messages sorted again. One without content
    /// removes the decision.
    pub async fn sender_preference_save(&self, preference: &SenderPreference) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        if preference.category.is_none() && preference.priority.is_none() && !preference.not_spam {
            sqlx::query("DELETE FROM sender_preferences WHERE email = ?")
                .bind(&preference.email)
                .execute(&mut *tx)
                .await?;
        } else {
            sqlx::query(
                "INSERT INTO sender_preferences (email, category, priority, set_at, not_spam) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (email) DO UPDATE SET category = ?2, priority = ?3, set_at = ?4, not_spam = ?5",
            )
            .bind(&preference.email)
            .bind(preference.category.map(Category::as_str))
            .bind(preference.priority)
            .bind(now_ms())
            .bind(preference.not_spam)
            .execute(&mut *tx)
            .await?;
        }
        // The person's own decision is newer than any rule's.
        sqlx::query(
            "UPDATE messages SET sorted = 0,
                fixed = fixed & ~((?2 IS NOT NULL) * 1 + (?3 IS NOT NULL) * 2)
             WHERE lower(from_email) = lower(?1)",
        )
        .bind(&preference.email)
        .bind(preference.category.map(Category::as_str))
        .bind(preference.priority)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Senders of bulk mail, most recent first. Junk and deleted mail does not count.
    pub async fn newsletters(&self) -> Result<Vec<Newsletter>> {
        #[derive(FromRow)]
        struct Row {
            email: String,
            name: String,
            category: String,
            total: u32,
            unread: u32,
            recent: u32,
            repeated: u32,
            in_inbox: u32,
            first_at: i64,
            last_at: i64,
            last_id: String,
            last_subject: String,
            unsubscribes: bool,
        }
        let rows: Vec<Row> = sqlx::query_as(
            "WITH bulk AS (
                 SELECT m.*, lower(m.from_email) AS sender,
                     ROW_NUMBER() OVER (PARTITION BY lower(m.from_email) ORDER BY m.received_at DESC, m.id DESC) AS place,
                     EXISTS (SELECT 1 FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id
                         WHERE l.message_id = m.id AND b.role = 'inbox') AS inbox
                 FROM messages m
                 WHERE (m.category = 'newsletters' OR (m.unsubscribes = 1 AND m.category <> 'spam'))
                   AND m.id NOT IN (SELECT l.message_id FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id
                       WHERE b.role IN ('junk', 'trash'))
             )
             SELECT sender AS email, MAX(from_name) AS name,
                 MAX(CASE WHEN place = 1 THEN category END) AS category,
                 COUNT(*) AS total, SUM(read = 0) AS unread, SUM(received_at >= ?) AS recent,
                 COUNT(*) - COUNT(DISTINCT subject) AS repeated, SUM(inbox) AS in_inbox,
                 MIN(received_at) AS first_at, MAX(received_at) AS last_at,
                 MAX(CASE WHEN place = 1 THEN id END) AS last_id,
                 MAX(CASE WHEN place = 1 THEN subject END) AS last_subject,
                 MAX(unsubscribes) AS unsubscribes
             FROM bulk GROUP BY sender ORDER BY last_at DESC LIMIT 500",
        )
        .bind(now_ms() - 30 * DAY_MS)
        .fetch_all(self.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| Newsletter {
                sender: Address::new(row.name, row.email),
                category: Category::parse(&row.category).unwrap_or(Category::Newsletters),
                total: row.total,
                unread: row.unread,
                recent: row.recent,
                repeated: row.repeated,
                in_inbox: row.in_inbox,
                first_at: row.first_at,
                last_at: row.last_at,
                last_message_id: row.last_id.into(),
                last_subject: row.last_subject,
                unsubscribes: row.unsubscribes,
            })
            .collect())
    }

    /// The ways to unsubscribe that a sender named most recently.
    pub async fn unsubscribe_links(&self, sender: &str) -> Result<Vec<String>> {
        let info: Option<String> = sqlx::query_scalar(
            "SELECT list_info FROM messages WHERE lower(from_email) = lower(?) AND unsubscribes = 1
             ORDER BY received_at DESC LIMIT 1",
        )
        .bind(sender)
        .fetch_optional(self.reader())
        .await?;
        let info: Option<ListInfo> = info.as_deref().map(serde_json::from_str).transpose()?;
        Ok(info.map(|info| info.unsubscribe).unwrap_or_default())
    }

    /// Whether an address is the person's own, in the contacts, or one they have written to.
    pub async fn is_known(&self, email: &str) -> Result<bool> {
        Ok(sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM identities WHERE lower(email) = lower(?1))
                OR EXISTS (SELECT 1 FROM contact_emails WHERE email = ?1)
                OR EXISTS (SELECT 1 FROM correspondents WHERE email = ?1 AND uses > 0)",
        )
        .bind(email)
        .fetch_one(self.reader())
        .await?)
    }

    /// Messages of a sender in the inboxes, newest first.
    pub async fn inbox_messages_from(&self, sender: &str) -> Result<Vec<MessageId>> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT m.id FROM messages m WHERE lower(m.from_email) = lower(?)
             AND EXISTS (SELECT 1 FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id
                 WHERE l.message_id = m.id AND b.role = 'inbox')
             ORDER BY m.received_at DESC",
        )
        .bind(sender)
        .fetch_all(self.reader())
        .await?;
        Ok(ids.into_iter().map(MessageId).collect())
    }
}
