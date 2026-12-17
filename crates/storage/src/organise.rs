//! Labels, contacts, rules and trusted senders.

use sqlx::{Sqlite, Transaction};
use velora_domain::{
    AccountId, Address, Contact, ContactId, Label, LabelId, MessageId, Rule, RuleId, keyword_for,
    now_ms,
};

use crate::{Database, Result};

/// Counts one message written to a person. The first two can make their mail a priority, so it is
/// sorted again then.
pub(crate) async fn correspondent_add(
    tx: &mut Transaction<'_, Sqlite>,
    person: &Address,
    at: i64,
) -> Result<()> {
    let uses: u32 = sqlx::query_scalar(
        "INSERT INTO correspondents (email, name, uses, last_used) VALUES (?1, ?2, 1, ?3)
         ON CONFLICT (email) DO UPDATE SET uses = uses + 1, last_used = MAX(last_used, ?3),
             name = CASE WHEN ?2 = '' THEN name ELSE ?2 END RETURNING uses",
    )
    .bind(&person.email)
    .bind(&person.name)
    .bind(at)
    .fetch_one(&mut **tx)
    .await?;
    if uses <= 2 {
        sqlx::query("UPDATE messages SET sorted = 0 WHERE lower(from_email) = lower(?)")
            .bind(&person.email)
            .execute(&mut **tx)
            .await?;
    }
    Ok(())
}

impl Database {
    pub async fn labels(&self) -> Result<Vec<Label>> {
        let rows: Vec<(String, String, String)> =
            sqlx::query_as("SELECT id, name, keyword FROM labels ORDER BY name")
                .fetch_all(self.reader())
                .await?;
        Ok(rows
            .into_iter()
            .map(|(id, name, keyword)| Label { id: id.into(), name, keyword })
            .collect())
    }

    pub async fn label_create(&self, name: &str) -> Result<Label> {
        let label =
            Label { id: LabelId::new(), name: name.trim().to_owned(), keyword: keyword_for(name) };
        sqlx::query("INSERT INTO labels (id, name, keyword) VALUES (?, ?, ?)")
            .bind(label.id.as_str())
            .bind(&label.name)
            .bind(&label.keyword)
            .execute(self.writer())
            .await?;
        Ok(label)
    }

    /// Changes the name shown here. The keyword on the server stays.
    pub async fn label_rename(&self, id: &LabelId, name: &str) -> Result<()> {
        sqlx::query("UPDATE labels SET name = ? WHERE id = ?")
            .bind(name.trim())
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    pub async fn label_delete(&self, id: &LabelId) -> Result<()> {
        sqlx::query("DELETE FROM labels WHERE id = ?")
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    pub async fn contacts(&self, search: &str) -> Result<Vec<Contact>> {
        let rows: Vec<(String, String, String, String)> = sqlx::query_as(
            "SELECT c.id, c.name, c.notes,
                    (SELECT json_group_array(email) FROM (SELECT email FROM contact_emails
                        WHERE contact_id = c.id ORDER BY position))
             FROM contacts c
             WHERE ?1 = '' OR instr(lower(c.name), ?1) > 0
                OR EXISTS (SELECT 1 FROM contact_emails e WHERE e.contact_id = c.id AND instr(lower(e.email), ?1) > 0)
             ORDER BY c.name COLLATE NOCASE, c.id LIMIT 1000",
        )
        .bind(search.trim().to_lowercase())
        .fetch_all(self.reader())
        .await?;
        rows.into_iter()
            .map(|(id, name, notes, emails)| {
                Ok(Contact { id: id.into(), name, notes, emails: serde_json::from_str(&emails)? })
            })
            .collect()
    }

    pub async fn contact_save(&self, contact: &Contact) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        sqlx::query(
            "INSERT INTO contacts (id, name, notes) VALUES (?1, ?2, ?3)
             ON CONFLICT (id) DO UPDATE SET name = ?2, notes = ?3",
        )
        .bind(contact.id.as_str())
        .bind(contact.name.trim())
        .bind(&contact.notes)
        .execute(&mut *tx)
        .await?;
        sqlx::query("DELETE FROM contact_emails WHERE contact_id = ?")
            .bind(contact.id.as_str())
            .execute(&mut *tx)
            .await?;
        for (position, email) in (0_i64..).zip(&contact.emails) {
            sqlx::query(
                "INSERT INTO contact_emails (contact_id, position, email) VALUES (?, ?, ?)",
            )
            .bind(contact.id.as_str())
            .bind(position)
            .bind(email.trim())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn contact_delete(&self, id: &ContactId) -> Result<()> {
        sqlx::query("DELETE FROM contacts WHERE id = ?")
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    /// Remembers people written to.
    pub async fn correspondents_add(&self, people: &[Address]) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        for person in people {
            correspondent_add(&mut tx, person, now_ms()).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Addresses for what has been typed so far: contacts, then people written to most, then
    /// senders of stored mail.
    pub async fn addresses_suggest(&self, typed: &str, limit: u32) -> Result<Vec<Address>> {
        let typed = typed.trim().to_lowercase();
        if typed.is_empty() {
            return Ok(Vec::new());
        }
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT name, email FROM (
                 SELECT c.name, e.email, 0 AS source, 0 AS uses FROM contacts c
                     JOIN contact_emails e ON e.contact_id = c.id
                     WHERE instr(lower(c.name || ' ' || e.email), ?1) > 0
                 UNION ALL
                 SELECT name, email, 1, uses FROM correspondents WHERE instr(lower(name || ' ' || email), ?1) > 0
                 UNION ALL
                 SELECT from_name, from_email, 2, 0 FROM (SELECT from_name, from_email FROM messages
                     ORDER BY received_at DESC LIMIT 2000) WHERE instr(lower(from_name || ' ' || from_email), ?1) > 0
             ) GROUP BY lower(email) ORDER BY MIN(source), MAX(uses) DESC, name LIMIT ?2",
        )
        .bind(typed)
        .bind(limit)
        .fetch_all(self.reader())
        .await?;
        Ok(rows.into_iter().map(|(name, email)| Address { name, email }).collect())
    }

    pub async fn rules(&self) -> Result<Vec<Rule>> {
        let rows: Vec<String> =
            sqlx::query_scalar("SELECT definition FROM rules ORDER BY position")
                .fetch_all(self.reader())
                .await?;
        rows.iter().map(|rule| Ok(serde_json::from_str(rule)?)).collect()
    }

    pub async fn rule_save(&self, rule: &Rule) -> Result<()> {
        sqlx::query(
            "INSERT INTO rules (id, position, account_id, definition)
             VALUES (?1, (SELECT COALESCE(MAX(position), 0) + 1 FROM rules), ?2, ?3)
             ON CONFLICT (id) DO UPDATE SET account_id = ?2, definition = ?3",
        )
        .bind(rule.id.as_str())
        .bind(rule.account_id.as_ref().map(AccountId::as_str))
        .bind(serde_json::to_string(rule)?)
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// Puts the rules in this order.
    pub async fn rules_order(&self, ids: &[RuleId]) -> Result<()> {
        let mut tx = self.writer().begin().await?;
        for (position, id) in (0_i64..).zip(ids) {
            sqlx::query("UPDATE rules SET position = ? WHERE id = ?")
                .bind(position)
                .bind(id.as_str())
                .execute(&mut *tx)
                .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn rule_delete(&self, id: &RuleId) -> Result<()> {
        sqlx::query("DELETE FROM rules WHERE id = ?")
            .bind(id.as_str())
            .execute(self.writer())
            .await?;
        Ok(())
    }

    /// New inbox messages that rules have not seen. With `body`, only those already downloaded.
    pub async fn messages_unruled(
        &self,
        account: &AccountId,
        body: bool,
    ) -> Result<Vec<MessageId>> {
        let ids: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM messages WHERE account_id = ? AND ruled = 0 AND (? = 0 OR body = 'present')
             ORDER BY received_at LIMIT 1000",
        )
        .bind(account.as_str())
        .bind(body)
        .fetch_all(self.reader())
        .await?;
        Ok(ids.into_iter().map(MessageId).collect())
    }

    pub async fn messages_mark_ruled(&self, ids: &[MessageId]) -> Result<()> {
        sqlx::query("UPDATE messages SET ruled = 1 WHERE id IN (SELECT value FROM json_each(?))")
            .bind(serde_json::to_string(ids)?)
            .execute(self.writer())
            .await?;
        Ok(())
    }

    pub async fn sender_is_trusted(&self, email: &str) -> Result<bool> {
        Ok(sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM trusted_senders WHERE email = ?)")
            .bind(email)
            .fetch_one(self.reader())
            .await?)
    }

    pub async fn sender_trust(&self, email: &str, trusted: bool) -> Result<()> {
        let statement = if trusted {
            "INSERT OR IGNORE INTO trusted_senders (email) VALUES (?)"
        } else {
            "DELETE FROM trusted_senders WHERE email = ?"
        };
        sqlx::query(statement).bind(email).execute(self.writer()).await?;
        Ok(())
    }

    pub async fn senders_trusted(&self) -> Result<Vec<String>> {
        Ok(sqlx::query_scalar("SELECT email FROM trusted_senders ORDER BY email")
            .fetch_all(self.reader())
            .await?)
    }
}
