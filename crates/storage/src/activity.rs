//! What happened: account events, rule runs, the timeline, and what has been announced.

use sqlx::{FromRow, QueryBuilder, Sqlite};
use velora_domain::{
    AccountId, Activity, ActivityKind, Address, MessageId, RuleId, RuleRun, TimelineEntry,
    TimelineKind, TimelineRequest, now_ms,
};

use crate::{Database, Result, decode, incoming::Recipients};

const KEEP_MS: i64 = 180 * 86_400_000;

#[derive(FromRow)]
struct ActivityRow {
    id: i64,
    at: i64,
    kind: String,
    account_id: Option<String>,
    detail: String,
}

impl ActivityRow {
    fn into_activity(self) -> Option<Activity> {
        Some(Activity {
            id: self.id,
            at: self.at,
            // One written by a newer version is left out.
            kind: ActivityKind::parse(&self.kind)?,
            account_id: self.account_id.map(AccountId),
            detail: self.detail,
        })
    }
}

fn timeline_kind(kind: ActivityKind) -> TimelineKind {
    match kind {
        ActivityKind::AccountConnected
        | ActivityKind::AccountRemoved
        | ActivityKind::SignInNeeded => TimelineKind::Account,
        ActivityKind::SyncFailed
        | ActivityKind::SyncRecovered
        | ActivityKind::SyncCompleted
        | ActivityKind::SendFailed => TimelineKind::Sync,
    }
}

impl Database {
    pub async fn activity_add(
        &self,
        kind: ActivityKind,
        account: Option<&AccountId>,
        detail: &str,
    ) -> Result<()> {
        sqlx::query("INSERT INTO activity (at, kind, account_id, detail) VALUES (?, ?, ?, ?)")
            .bind(now_ms())
            .bind(kind.as_str())
            .bind(account.map(AccountId::as_str))
            .bind(detail)
            .execute(self.writer())
            .await?;
        Ok(())
    }

    pub async fn activity(&self, account: &AccountId, limit: u32) -> Result<Vec<Activity>> {
        let rows: Vec<ActivityRow> =
            sqlx::query_as("SELECT * FROM activity WHERE account_id = ? ORDER BY id DESC LIMIT ?")
                .bind(account.as_str())
                .bind(limit)
                .fetch_all(self.reader())
                .await?;
        Ok(rows.into_iter().filter_map(ActivityRow::into_activity).collect())
    }

    /// Forgets what is too old to matter.
    pub async fn activity_prune(&self) -> Result<()> {
        let before = now_ms() - KEEP_MS;
        for statement in [
            "DELETE FROM activity WHERE at < ?",
            "DELETE FROM rule_runs WHERE at < ?",
            "DELETE FROM announced WHERE at < ?",
        ] {
            sqlx::query(statement).bind(before).execute(self.writer()).await?;
        }
        Ok(())
    }

    /// Whether the person has not been told about this yet. Afterwards they have.
    pub async fn announce_once(&self, key: &str) -> Result<bool> {
        let added = sqlx::query("INSERT OR IGNORE INTO announced (key, at) VALUES (?, ?)")
            .bind(key)
            .bind(now_ms())
            .execute(self.writer())
            .await?;
        Ok(added.rows_affected() > 0)
    }

    pub async fn rule_run_add(
        &self,
        rule: &RuleId,
        message: &MessageId,
        actions: &str,
        error: Option<&str>,
    ) -> Result<()> {
        // The rule or the message may be gone by now.
        sqlx::query(
            "INSERT INTO rule_runs (rule_id, message_id, at, actions, error)
             SELECT r.id, m.id, ?3, ?4, ?5 FROM rules r, messages m WHERE r.id = ?1 AND m.id = ?2",
        )
        .bind(rule.as_str())
        .bind(message.as_str())
        .bind(now_ms())
        .bind(actions)
        .bind(error)
        .execute(self.writer())
        .await?;
        Ok(())
    }

    /// When rules ran, the latest first.
    pub async fn rule_runs(&self, rule: Option<&RuleId>, limit: u32) -> Result<Vec<RuleRun>> {
        #[derive(FromRow)]
        struct Row {
            id: i64,
            rule_id: String,
            message_id: Option<String>,
            subject: String,
            from_name: String,
            from_email: String,
            at: i64,
            actions: String,
            error: Option<String>,
        }
        let rows: Vec<Row> = sqlx::query_as(
            "SELECT r.id, r.rule_id, r.message_id, m.subject, m.from_name, m.from_email, r.at, r.actions, r.error
             FROM rule_runs r JOIN messages m ON m.id = r.message_id
             WHERE ?1 IS NULL OR r.rule_id = ?1 ORDER BY r.id DESC LIMIT ?2",
        )
        .bind(rule.map(RuleId::as_str))
        .bind(limit)
        .fetch_all(self.reader())
        .await?;
        Ok(rows
            .into_iter()
            .map(|row| RuleRun {
                id: row.id,
                rule_id: row.rule_id.into(),
                message_id: row.message_id.map(MessageId),
                subject: row.subject,
                from: Address::new(row.from_name, row.from_email),
                at: row.at,
                actions: row.actions,
                error: row.error,
            })
            .collect())
    }

    /// Everything that happened, the latest first. Scheduled messages and reminders lie ahead.
    pub async fn timeline(&self, request: &TimelineRequest) -> Result<Vec<TimelineEntry>> {
        let wants = |kinds: &[TimelineKind]| {
            request.kinds.is_empty() || kinds.iter().any(|kind| request.kinds.contains(kind))
        };
        let person = request.person.trim().to_lowercase();
        let mut entries = Vec::new();
        if wants(&[TimelineKind::Received, TimelineKind::Sent, TimelineKind::Replied]) {
            self.timeline_messages(request, &person, &mut entries).await?;
        }
        if wants(&[TimelineKind::Scheduled]) {
            for draft in self.drafts().await? {
                let Some(at) = draft.send_at else { continue };
                let to = draft.content.recipients().map(display).collect::<Vec<_>>().join(", ");
                entries.push(TimelineEntry {
                    key: format!("draft/{}", draft.id),
                    at,
                    kind: TimelineKind::Scheduled,
                    account_id: Some(draft.account_id),
                    title: to,
                    detail: draft.content.subject,
                    message_id: None,
                    draft_id: Some(draft.id),
                    activity: None,
                });
            }
        }
        if wants(&[TimelineKind::FollowUp]) {
            let resolved = self.follow_ups_resolved(request.limit).await?;
            for follow_up in self.follow_ups_open().await?.into_iter().chain(resolved) {
                entries.push(TimelineEntry {
                    key: format!("follow-up/{}", follow_up.id),
                    at: follow_up.resolved_at.unwrap_or(follow_up.due_at),
                    kind: TimelineKind::FollowUp,
                    account_id: Some(follow_up.account_id),
                    title: follow_up.people.iter().map(display).collect::<Vec<_>>().join(", "),
                    detail: follow_up.subject,
                    message_id: Some(follow_up.message_id),
                    draft_id: None,
                    activity: None,
                });
            }
        }
        // Account events and rules involve no person.
        if wants(&[TimelineKind::Account, TimelineKind::Sync]) && person.is_empty() {
            let rows: Vec<ActivityRow> = sqlx::query_as(
                "SELECT * FROM activity WHERE (?1 IS NULL OR account_id = ?1)
                 AND at >= ?2 AND at < ?3 ORDER BY id DESC LIMIT ?4",
            )
            .bind(request.account_id.as_ref().map(AccountId::as_str))
            .bind(request.since.unwrap_or(0))
            .bind(request.before.unwrap_or(i64::MAX))
            .bind(request.limit)
            .fetch_all(self.reader())
            .await?;
            for activity in rows.into_iter().filter_map(ActivityRow::into_activity) {
                entries.push(TimelineEntry {
                    key: format!("activity/{}", activity.id),
                    at: activity.at,
                    kind: timeline_kind(activity.kind),
                    account_id: activity.account_id,
                    title: String::new(),
                    detail: activity.detail,
                    message_id: None,
                    draft_id: None,
                    activity: Some(activity.kind),
                });
            }
        }
        if wants(&[TimelineKind::Rule]) && request.account_id.is_none() {
            let names: std::collections::HashMap<_, _> =
                self.rules().await?.into_iter().map(|rule| (rule.id, rule.name)).collect();
            for run in self.rule_runs(None, request.limit).await? {
                entries.push(TimelineEntry {
                    key: format!("rule/{}", run.id),
                    at: run.at,
                    kind: TimelineKind::Rule,
                    account_id: None,
                    title: names.get(&run.rule_id).cloned().unwrap_or_default(),
                    detail: format!("{}: {}", run.subject, run.actions),
                    message_id: run.message_id,
                    draft_id: None,
                    activity: None,
                });
            }
        }
        entries.retain(|entry| {
            (request.kinds.is_empty() || request.kinds.contains(&entry.kind))
                && (request.account_id.is_none() || request.account_id == entry.account_id)
                && request.since.is_none_or(|since| entry.at >= since)
                && request.before.is_none_or(|before| entry.at < before)
                && (person.is_empty()
                    || matches!(
                        entry.kind,
                        TimelineKind::Received | TimelineKind::Sent | TimelineKind::Replied
                    )
                    || entry.title.to_lowercase().contains(&person))
        });
        entries.sort_by(|a, b| b.at.cmp(&a.at).then_with(|| b.key.cmp(&a.key)));
        entries.truncate(request.limit as usize);
        Ok(entries)
    }

    async fn timeline_messages(
        &self,
        request: &TimelineRequest,
        person: &str,
        entries: &mut Vec<TimelineEntry>,
    ) -> Result<()> {
        #[derive(FromRow)]
        struct Row {
            id: String,
            account_id: String,
            from_name: String,
            from_email: String,
            recipients: String,
            subject: String,
            received_at: i64,
            kind: String,
        }
        let mut sql = QueryBuilder::<Sqlite>::new(
            "SELECT * FROM (SELECT m.id, m.account_id, m.from_name, m.from_email, m.recipients, m.subject, m.received_at,
                 CASE WHEN lower(m.from_email) NOT IN (SELECT lower(email) FROM identities) THEN 'received'
                      WHEN EXISTS (SELECT 1 FROM message_references r WHERE r.message_id = m.id) THEN 'replied'
                      ELSE 'sent' END AS kind
             FROM messages m
             WHERE m.id NOT IN (SELECT l.message_id FROM locations l JOIN mailboxes b ON b.id = l.mailbox_id
                     WHERE b.role IN ('junk', 'trash', 'drafts'))
               AND m.received_at >= ",
        );
        sql.push_bind(request.since.unwrap_or(0))
            .push(" AND m.received_at < ")
            .push_bind(request.before.unwrap_or(i64::MAX));
        if let Some(account) = &request.account_id {
            sql.push(" AND m.account_id = ").push_bind(account.as_str().to_owned());
        }
        if !person.is_empty() {
            sql.push(
                " AND instr(lower(m.from_name || ' ' || m.from_email || ' ' || m.recipients), ",
            )
            .push_bind(person.to_owned())
            .push(") > 0");
        }
        sql.push(" ORDER BY m.received_at DESC)");
        if !request.kinds.is_empty() {
            let kinds: Vec<&str> = request.kinds.iter().map(|kind| kind.as_str()).collect();
            sql.push(" WHERE kind IN (SELECT value FROM json_each(")
                .push_bind(serde_json::to_string(&kinds)?)
                .push("))");
        }
        sql.push(" LIMIT ").push_bind(request.limit);
        let rows: Vec<Row> = sql.build_query_as().fetch_all(self.reader()).await?;
        for row in rows {
            let kind = decode(&row.kind, TimelineKind::parse)?;
            let title = if kind == TimelineKind::Received {
                display(&Address::new(row.from_name, row.from_email))
            } else {
                let recipients: Recipients = serde_json::from_str(&row.recipients)?;
                recipients.to.iter().map(display).collect::<Vec<_>>().join(", ")
            };
            entries.push(TimelineEntry {
                key: format!("message/{}", row.id),
                at: row.received_at,
                kind,
                account_id: Some(row.account_id.into()),
                title,
                detail: row.subject,
                message_id: Some(row.id.into()),
                draft_id: None,
                activity: None,
            });
        }
        Ok(())
    }
}

fn display(address: &Address) -> String {
    if address.name.is_empty() { address.email.clone() } else { address.name.clone() }
}
