//! People and what was exchanged with them, gathered from stored mail. Nothing is looked up
//! elsewhere.

use std::collections::{HashMap, HashSet};

use sqlx::{FromRow, QueryBuilder, Sqlite};
use velora_domain::{
    AccountId, Address, AttachmentEntry, AttachmentKind, AttachmentRequest, AttachmentSort,
    PersonProfile, PersonSummary,
};

use crate::{Database, Result};

#[derive(FromRow)]
struct AttachmentRow {
    id: Option<String>,
    name: String,
    mime: String,
    size: i64,
    message_id: String,
    thread_id: String,
    account_id: String,
    from_name: String,
    from_email: String,
    subject: String,
    received_at: i64,
}

impl From<AttachmentRow> for AttachmentEntry {
    fn from(row: AttachmentRow) -> Self {
        Self {
            kind: AttachmentKind::of(&row.name, &row.mime),
            id: row.id.map(Into::into),
            name: row.name,
            size: u64::try_from(row.size).unwrap_or(0),
            message_id: row.message_id.into(),
            thread_id: row.thread_id.into(),
            account_id: row.account_id.into(),
            from: Address::new(row.from_name, row.from_email),
            subject: row.subject,
            received_at: row.received_at,
        }
    }
}

const FROM: &str = "m.id AS message_id, m.thread_id, m.account_id, m.from_name, m.from_email, m.subject, m.received_at";
const PLACED: &str = "m.id NOT IN (SELECT l.message_id FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id WHERE b.role IN ('junk', 'trash'))";

/// Escapes the wildcards of LIKE.
fn pattern(text: &str) -> String {
    text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

fn push_kind(sql: &mut QueryBuilder<Sqlite>, kind: AttachmentKind) {
    let mut first = true;
    let mut either = |sql: &mut QueryBuilder<Sqlite>| {
        if !std::mem::take(&mut first) {
            sql.push(" OR ");
        }
    };
    let (endings, types) = kind.marks();
    for ending in endings {
        either(sql);
        sql.push("lower(x.name) LIKE ").push_bind(format!("%.{ending}"));
    }
    for start in types {
        either(sql);
        sql.push("lower(x.mime) LIKE ").push_bind(format!("{start}%"));
    }
}

impl Database {
    /// Files attached to stored messages. Messages whose content has not been downloaded have one
    /// entry without a name.
    pub async fn attachments(&self, request: &AttachmentRequest) -> Result<Vec<AttachmentEntry>> {
        let mut sql =
            QueryBuilder::<Sqlite>::new("SELECT * FROM (SELECT x.id, x.name, x.mime, x.size, ");
        sql.push(FROM)
            .push(" FROM attachments x JOIN messages m ON m.id = x.message_id WHERE x.inline = 0 AND ")
            .push(PLACED);
        push_filters(&mut sql, request);
        match request.kind {
            None => {}
            Some(AttachmentKind::Other) => {
                sql.push(" AND NOT (");
                let known = AttachmentKind::ALL.iter().filter(|k| **k != AttachmentKind::Other);
                for (index, kind) in known.enumerate() {
                    if index > 0 {
                        sql.push(" OR ");
                    }
                    push_kind(&mut sql, *kind);
                }
                sql.push(")");
            }
            Some(kind) => {
                sql.push(" AND (");
                push_kind(&mut sql, kind);
                sql.push(")");
            }
        }
        let search = request.search.trim().to_lowercase();
        if !search.is_empty() {
            sql.push(" AND lower(x.name || ' ' || m.subject || ' ' || m.from_name || ' ' || m.from_email) LIKE ")
                .push_bind(format!("%{}%", pattern(&search)))
                .push(" ESCAPE '\\'");
        }
        // Nothing is known about files that are still on the server, so any wish rules them out.
        if request.kind.is_none() && search.is_empty() {
            sql.push(" UNION ALL SELECT NULL, '', '', m.size, ")
                .push(FROM)
                .push(" FROM messages m WHERE m.has_attachments = 1 AND m.body = 'missing' AND ")
                .push(PLACED);
            push_filters(&mut sql, request);
        }
        sql.push(") ORDER BY ").push(match request.sort {
            AttachmentSort::Newest => "received_at DESC, message_id, name",
            AttachmentSort::Largest => "size DESC, received_at DESC",
            AttachmentSort::Name => "name = '', name COLLATE NOCASE, received_at DESC",
        });
        sql.push(" LIMIT ")
            .push_bind(request.limit.clamp(1, 500))
            .push(" OFFSET ")
            .push_bind(request.offset);
        let rows: Vec<AttachmentRow> = sql.build_query_as().fetch_all(self.reader()).await?;
        Ok(rows.into_iter().map(AttachmentEntry::from).collect())
    }

    /// People written to or heard from, and contacts. Mailing lists and machines are left out.
    pub async fn people(&self, search: &str, limit: u32) -> Result<Vec<PersonSummary>> {
        let search = search.trim().to_lowercase();
        let senders: Vec<(String, String, u32, i64)> = sqlx::query_as(
            "SELECT lower(from_email), MAX(from_name), COUNT(*), MAX(received_at) FROM messages
             WHERE category IN ('people', 'work')
               AND (?1 = '' OR instr(lower(from_name || ' ' || from_email), ?1) > 0)
             GROUP BY lower(from_email) ORDER BY MAX(received_at) DESC LIMIT 2000",
        )
        .bind(&search)
        .fetch_all(self.reader())
        .await?;
        let written: Vec<(String, String, u32, i64)> = sqlx::query_as(
            "SELECT lower(email), name, uses, last_used FROM correspondents
             WHERE ?1 = '' OR instr(lower(name || ' ' || email), ?1) > 0 ORDER BY last_used DESC LIMIT 2000",
        )
        .bind(&search)
        .fetch_all(self.reader())
        .await?;
        let contacts: Vec<(String, String)> = sqlx::query_as(
            "SELECT lower(e.email), c.name FROM contacts c JOIN contact_emails e ON e.contact_id = c.id
             WHERE ?1 = '' OR instr(lower(c.name || ' ' || e.email), ?1) > 0",
        )
        .bind(&search)
        .fetch_all(self.reader())
        .await?;
        let own: HashSet<String> =
            self.identities().await?.into_iter().map(|i| i.email.to_lowercase()).collect();
        let preferred: HashSet<String> = self
            .sender_preferences()
            .await?
            .into_iter()
            .filter(|preference| preference.priority == Some(true))
            .map(|preference| preference.email.to_lowercase())
            .collect();

        let mut people = People::default();
        // Names the person gave come first.
        for (email, name) in contacts {
            people.entry(email, name).contact = true;
        }
        for (email, name, uses, at) in written {
            let person = people.entry(email, name);
            person.written = uses;
            person.last_at = person.last_at.max(Some(at));
        }
        for (email, name, count, at) in senders {
            let person = people.entry(email, name);
            person.received = count;
            person.last_at = person.last_at.max(Some(at));
        }
        let mut people: Vec<PersonSummary> = people
            .0
            .into_iter()
            .filter(|(email, _)| !own.contains(email))
            .map(|(_, p)| p)
            .collect();
        for person in &mut people {
            person.priority = preferred.contains(&person.address.email);
        }
        people.sort_by(|a, b| {
            b.last_at.cmp(&a.last_at).then_with(|| a.address.email.cmp(&b.address.email))
        });
        people.truncate(limit as usize);
        Ok(people)
    }

    /// Everything stored about one address.
    pub async fn person(&self, email: &str) -> Result<PersonProfile> {
        const OWN: &str = "lower(m.from_email) IN (SELECT lower(email) FROM identities)";
        let email = email.trim().to_lowercase();
        // Recipients are indexed as text. The exact address is compared afterwards.
        let written = |sql: &mut QueryBuilder<Sqlite>| {
            sql.push("(m.rid IN (SELECT rowid FROM message_fts WHERE message_fts MATCH ")
                .push_bind(format!("recipients : \"{}\"", email.replace('"', "\"\"")))
                .push(") AND instr(lower(m.recipients), ")
                .push_bind(format!("\"email\":\"{email}\""))
                .push(") > 0 AND ")
                .push(OWN)
                .push(")");
        };
        let received: (u32, Option<i64>, Option<i64>, Option<String>) = sqlx::query_as(
            "SELECT COUNT(*), MIN(received_at), MAX(received_at), MAX(from_name) FROM messages WHERE lower(from_email) = ?",
        )
        .bind(&email)
        .fetch_one(self.reader())
        .await?;
        let mut sql = QueryBuilder::<Sqlite>::new(
            "SELECT COUNT(*), MIN(m.received_at), MAX(m.received_at) FROM messages m WHERE ",
        );
        written(&mut sql);
        let sent: (u32, Option<i64>, Option<i64>) =
            sql.build_query_as().fetch_one(self.reader()).await?;
        let mut sql =
            QueryBuilder::<Sqlite>::new("SELECT DISTINCT m.account_id FROM messages m WHERE ");
        sql.push("lower(m.from_email) = ").push_bind(email.clone()).push(" OR ");
        written(&mut sql);
        let accounts: Vec<String> = sql.build_query_scalar().fetch_all(self.reader()).await?;
        let messages = self
            .summaries(|sql| {
                sql.push("lower(m.from_email) = ").push_bind(email.clone()).push(" OR ");
                written(sql);
                sql.push(" ORDER BY m.received_at DESC LIMIT 25");
            })
            .await?;
        let contact =
            self.contacts(&email).await?.into_iter().find(|contact| {
                contact.emails.iter().any(|known| known.eq_ignore_ascii_case(&email))
            });
        let preference = self
            .sender_preferences()
            .await?
            .into_iter()
            .find(|preference| preference.email.eq_ignore_ascii_case(&email));
        let attachments = self
            .attachments(&AttachmentRequest {
                search: String::new(),
                kind: None,
                account_id: None,
                sender: Some(email.clone()),
                thread_id: None,
                since: None,
                before: None,
                sort: AttachmentSort::Newest,
                offset: 0,
                limit: 12,
            })
            .await?;
        let name = contact.as_ref().map(|contact| contact.name.clone());
        Ok(PersonProfile {
            address: Address::new(name.or(received.3).unwrap_or_default(), email.clone()),
            contact,
            preference,
            received: received.0,
            sent: sent.0,
            first_at: [received.1, sent.1].into_iter().flatten().min(),
            last_received_at: received.2,
            last_sent_at: sent.2,
            account_ids: accounts.into_iter().map(AccountId).collect(),
            messages,
            attachments,
            follow_ups: self.follow_ups_with(&email).await?,
        })
    }
}

#[derive(Default)]
struct People(HashMap<String, PersonSummary>);

impl People {
    fn entry(&mut self, email: String, name: String) -> &mut PersonSummary {
        let person = self.0.entry(email.clone()).or_insert_with(|| PersonSummary {
            address: Address::new("", email),
            contact: false,
            received: 0,
            written: 0,
            last_at: None,
            priority: false,
        });
        if person.address.name.is_empty() {
            person.address.name = name;
        }
        person
    }
}

fn push_filters(sql: &mut QueryBuilder<Sqlite>, request: &AttachmentRequest) {
    if let Some(account) = &request.account_id {
        sql.push(" AND m.account_id = ").push_bind(AccountId::as_str(account).to_owned());
    }
    if let Some(sender) = &request.sender {
        sql.push(" AND lower(m.from_email) = ").push_bind(sender.to_lowercase());
    }
    if let Some(thread) = &request.thread_id {
        sql.push(" AND m.thread_id = ").push_bind(thread.as_str().to_owned());
    }
    if let Some(since) = request.since {
        sql.push(" AND m.received_at >= ").push_bind(since);
    }
    if let Some(before) = request.before {
        sql.push(" AND m.received_at < ").push_bind(before);
    }
}
