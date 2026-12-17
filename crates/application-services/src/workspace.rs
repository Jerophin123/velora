//! Follow-ups, the timeline, newsletters, attachments, people and the health of accounts.

use std::collections::HashSet;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use velora_domain::{
    AccountId, AccountStatus, Activity, AttachmentEntry, AttachmentId, AttachmentRequest, FollowUp,
    FollowUpId, FollowUpKind, FollowUpSuggestion, InboxKind, ListFilter, ListRequest,
    MailStatistics, MailView, MailboxRole, MessageId, MessageSummary, Newsletter, PersonProfile,
    PersonSummary, PrioritySignals, Rule, RuleId, RuleRun, SenderPreference, StatisticsRequest,
    TimelineEntry, TimelineRequest, now_ms,
};

use crate::{
    Result, ServiceError, Services,
    mail::{ActionResult, MessageAction},
    maintenance::PendingChange,
};

const DAY_MS: i64 = 86_400_000;
/// Larger pictures are not previewed.
const LARGEST_PICTURE: usize = 12 * 1024 * 1024;
const PREVIEW_TEXT: usize = 20_000;

dto! {
    pub struct FollowUps {
        /// The next one first.
        pub open: Vec<FollowUp>,
        /// Answered or done, the latest first.
        pub resolved: Vec<FollowUp>,
    }
}

dto! {
    #[derive(Copy, Eq)]
    pub enum CleanUp {
        Archive,
        /// Archives everything but the latest message.
        KeepLatest,
        MarkRead,
        Trash,
    }
}

dto! {
    /// Something that is safe to show without another program.
    #[serde(tag = "type", rename_all_fields = "camelCase")]
    pub enum AttachmentPreview {
        Picture { url: String },
        Text { text: String, cut: bool },
        /// This kind of file is not shown here.
        None,
    }
}

dto! {
    pub struct RulePreview {
        /// How many recent messages were compared.
        pub checked: u32,
        pub messages: Vec<MessageSummary>,
    }
}

dto! {
    /// The connection of one account, as it really is.
    pub struct AccountDiagnostics {
        pub account_id: AccountId,
        pub status: AccountStatus,
        pub connected_at: Option<i64>,
        pub last_sync_at: Option<i64>,
        /// The server reports changes by itself. Otherwise VELORA asks every few minutes.
        pub pushes: bool,
        pub capabilities: Vec<String>,
        pub last_error: Option<String>,
        pub last_error_at: Option<i64>,
        pub failures: u32,
        /// Changes made here that the server has not confirmed, or that it refused.
        pub changes: Vec<PendingChange>,
        pub activity: Vec<Activity>,
    }
}

/// Finds a question in what the author wrote, not in what they quoted or linked to.
fn asks(text: &str) -> bool {
    let own = text.lines().map(str::trim).take_while(|line| {
        !(line.ends_with("wrote:") || line.starts_with("-----") || *line == "--")
    });
    own.filter(|line| !line.starts_with('>'))
        .flat_map(str::split_whitespace)
        .map(|word| word.trim_end_matches(['"', '\'', ')', '”', '’', '!', '.']))
        .any(|word| {
            word.ends_with(['?', '？', '؟']) && word.chars().count() > 1 && !word.contains("://")
        })
}

/// What a picture really is. The sender's claim is not trusted.
fn picture_type(data: &[u8]) -> Option<&'static str> {
    match data {
        [0x89, b'P', b'N', b'G', ..] => Some("image/png"),
        [0xff, 0xd8, 0xff, ..] => Some("image/jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("image/gif"),
        [b'B', b'M', ..] => Some("image/bmp"),
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => Some("image/webp"),
        _ => None,
    }
}

fn future(at: i64) -> Result<i64> {
    if at <= now_ms() {
        return Err(ServiceError::invalid("Please choose a time in the future."));
    }
    Ok(at)
}

impl Services {
    pub async fn follow_ups(&self) -> Result<FollowUps> {
        Ok(FollowUps {
            open: self.db.follow_ups_open().await?,
            resolved: self.db.follow_ups_resolved(50).await?,
        })
    }

    pub async fn follow_ups_of(&self, message: &MessageId) -> Result<Vec<FollowUp>> {
        Ok(self.db.follow_ups_of_conversation(message).await?)
    }

    pub async fn follow_up_set(
        &self,
        message: &MessageId,
        kind: FollowUpKind,
        due_at: i64,
        note: &str,
    ) -> Result<()> {
        let note: String = note.trim().chars().take(500).collect();
        self.db.follow_up_set(message, kind, future(due_at)?, &note).await?;
        self.engine.follow_ups_changed();
        Ok(())
    }

    /// Completes a follow-up, or opens it again.
    pub async fn follow_up_resolve(&self, id: &FollowUpId, done: bool) -> Result<()> {
        self.db.follow_up_resolve(id, done).await?;
        self.engine.follow_ups_changed();
        Ok(())
    }

    pub async fn follow_up_reschedule(&self, id: &FollowUpId, due_at: i64) -> Result<()> {
        self.db.follow_up_reschedule(id, future(due_at)?).await?;
        self.engine.follow_ups_changed();
        Ok(())
    }

    pub async fn follow_up_delete(&self, id: &FollowUpId) -> Result<()> {
        self.db.follow_up_delete(id).await?;
        self.engine.follow_ups_changed();
        Ok(())
    }

    /// Never proposes a follow-up for this message again.
    pub async fn follow_up_dismiss(&self, message: &MessageId, kind: FollowUpKind) -> Result<()> {
        self.db.follow_up_dismiss(message, kind).await?;
        self.engine.follow_ups_changed();
        Ok(())
    }

    /// Conversations that stopped at a question. An unanswered message without one is left alone.
    pub async fn follow_up_suggestions(&self) -> Result<Vec<FollowUpSuggestion>> {
        let now = now_ms();
        let mut found = Vec::new();
        for (kind, newest) in
            [(FollowUpKind::Respond, now), (FollowUpKind::Reply, now - 3 * DAY_MS)]
        {
            let silent = self.db.messages_unanswered(kind, now - 21 * DAY_MS, newest, 60).await?;
            let silent: Vec<_> = silent.into_iter().filter(|m| asks(&m.text)).take(12).collect();
            let ids: Vec<MessageId> = silent.iter().map(|m| m.id.clone()).collect();
            for message in self.db.message_summaries(&ids).await? {
                let direct = silent.iter().any(|m| m.id == message.id && m.direct);
                let reason = match (kind, direct) {
                    (FollowUpKind::Respond, true) => "Asks you a question.".to_owned(),
                    (FollowUpKind::Respond, false) => {
                        "Asks a question to you and others.".to_owned()
                    }
                    (FollowUpKind::Reply, _) => {
                        let days = (now - message.received_at) / DAY_MS;
                        format!("You asked a question {days} days ago. No answer yet.")
                    }
                };
                found.push(FollowUpSuggestion { message, kind, reason });
            }
        }
        Ok(found)
    }

    pub async fn timeline(&self, mut request: TimelineRequest) -> Result<Vec<TimelineEntry>> {
        request.limit = request.limit.clamp(1, 1000);
        Ok(self.db.timeline(&request).await?)
    }

    pub async fn inbox_kinds(&self) -> Result<Vec<InboxKind>> {
        Ok(self.db.inbox_kinds().await?)
    }

    pub async fn priority_unread(&self) -> Result<u32> {
        Ok(self.db.priority_unread().await?)
    }

    /// Counts for at most a quarter of a year.
    pub async fn statistics(&self, request: StatisticsRequest) -> Result<MailStatistics> {
        if request.days.len() > 93 || !request.days.is_sorted() {
            return Err(ServiceError::invalid("These are not consecutive days."));
        }
        Ok(self.db.statistics(&request).await?)
    }

    pub async fn newsletters(&self) -> Result<Vec<Newsletter>> {
        Ok(self.db.newsletters().await?)
    }

    /// The ways to unsubscribe that a sender names. Nothing is opened or sent here.
    pub async fn unsubscribe_links(&self, sender: &str) -> Result<Vec<String>> {
        Ok(self.db.unsubscribe_links(sender).await?)
    }

    /// Tidies the messages of one sender in the inboxes.
    pub async fn newsletter_clean_up(&self, sender: &str, how: CleanUp) -> Result<ActionResult> {
        let mut ids = self.db.inbox_messages_from(sender).await?;
        if how == CleanUp::KeepLatest && !ids.is_empty() {
            ids.remove(0);
        }
        let action = match how {
            CleanUp::Archive | CleanUp::KeepLatest => MessageAction::Archive,
            CleanUp::MarkRead => MessageAction::Read { on: true },
            CleanUp::Trash => MessageAction::Trash,
        };
        self.messages_act(&ids, &action, None).await
    }

    pub async fn attachments(
        &self,
        mut request: AttachmentRequest,
    ) -> Result<Vec<AttachmentEntry>> {
        request.limit = request.limit.clamp(1, 200);
        Ok(self.db.attachments(&request).await?)
    }

    /// Pictures and plain text can be looked at here. Nothing else is, and no file is ever run.
    pub async fn attachment_preview(&self, id: &AttachmentId) -> Result<AttachmentPreview> {
        let file = self.attachment_file(id).await?;
        if let Some(mime) = picture_type(&file.data) {
            return Ok(if file.data.len() > LARGEST_PICTURE {
                AttachmentPreview::None
            } else {
                let data = STANDARD.encode(&file.data);
                AttachmentPreview::Picture { url: format!("data:{mime};base64,{data}") }
            });
        }
        let name = file.name.to_lowercase();
        let readable = file.mime.starts_with("text/plain")
            || [".txt", ".md", ".csv", ".log", ".json", ".ics"].iter().any(|e| name.ends_with(e));
        if !readable || file.data.contains(&0) {
            return Ok(AttachmentPreview::None);
        }
        let start = &file.data[..file.data.len().min(PREVIEW_TEXT * 4)];
        let all = String::from_utf8_lossy(start);
        let text: String = all.chars().take(PREVIEW_TEXT).collect();
        let cut = start.len() < file.data.len() || text.len() < all.len();
        Ok(AttachmentPreview::Text { text, cut })
    }

    pub async fn people(&self, search: &str) -> Result<Vec<PersonSummary>> {
        Ok(self.db.people(search, 200).await?)
    }

    pub async fn person(&self, email: &str) -> Result<PersonProfile> {
        Ok(self.db.person(email).await?)
    }

    pub async fn sender_preferences(&self) -> Result<Vec<SenderPreference>> {
        Ok(self.db.sender_preferences().await?)
    }

    /// Remembers how mail from someone should be sorted, also for mail that is already here.
    pub async fn sender_preference_save(&self, mut preference: SenderPreference) -> Result<()> {
        preference.email = preference.email.trim().to_lowercase();
        velora_domain::Address::new("", &preference.email).validate()?;
        self.db.sender_preference_save(&preference).await?;
        self.engine.sort_now().await?;
        self.engine.notify_changed();
        Ok(())
    }

    /// Uses other signals for priority from now on.
    pub async fn priority_signals_changed(&self, signals: PrioritySignals) -> Result<()> {
        self.engine.set_priority_signals(signals);
        self.db.sorting_reset(None).await?;
        self.engine.sort();
        Ok(())
    }

    pub async fn rules_order(&self, ids: &[RuleId]) -> Result<()> {
        Ok(self.db.rules_order(ids).await?)
    }

    /// Recent inbox messages that a rule would match. Changes nothing.
    pub async fn rule_preview(&self, rule: &Rule) -> Result<RulePreview> {
        rule.validate()?;
        let request = ListRequest {
            view: MailView::Unified { role: MailboxRole::Inbox },
            filter: ListFilter::All,
            query: String::new(),
            after: None,
            limit: 200,
        };
        let recent = self.db.messages_list(&request).await?.messages;
        let checked = u32::try_from(recent.len()).unwrap_or(u32::MAX);
        let mut messages = Vec::new();
        for message in recent {
            let facts = self.db.message_facts(&message.id).await?;
            let fits = velora_sync_engine::subject_of(&message.account_id, &facts, |subject| {
                rule.describes(subject)
            });
            if fits {
                messages.push(message);
            }
        }
        Ok(RulePreview { checked, messages })
    }

    pub async fn rule_runs(&self, rule: Option<&RuleId>) -> Result<Vec<RuleRun>> {
        Ok(self.db.rule_runs(rule, 100).await?)
    }

    pub async fn account_diagnostics(&self, id: &AccountId) -> Result<AccountDiagnostics> {
        let account = self.db.account(id).await?;
        let health = self.engine.health(id);
        let mut changes = self.storage_changes().await?;
        changes.retain(|change| change.account_id == *id);
        let (last_error_at, last_error) = health.last_error.unzip();
        Ok(AccountDiagnostics {
            account_id: id.clone(),
            status: self.status_of(id),
            connected_at: health.connected_at,
            last_sync_at: account.last_sync_at,
            pushes: health.pushes,
            capabilities: health.capabilities,
            last_error,
            last_error_at,
            failures: health.failures,
            changes,
            activity: self.db.activity(id, 50).await?,
        })
    }

    /// Has mail from these people sorted again, for example after they became contacts.
    pub(crate) async fn sort_again(&self, emails: &[String]) -> Result<()> {
        if !emails.is_empty() {
            self.db.sorting_reset(Some(emails)).await?;
            self.engine.sort();
        }
        Ok(())
    }

    /// Leaves out messages that were announced before, for example because the same message arrived
    /// in two accounts. They count as announced afterwards.
    pub async fn unannounced(&self, messages: &[MessageId]) -> Result<Vec<MessageSummary>> {
        let mut new = Vec::new();
        let mut seen = HashSet::new();
        for message in self.db.message_summaries(messages).await? {
            let facts = self.db.message_facts(&message.id).await?;
            let key = facts.message_id.unwrap_or_else(|| message.id.0.clone());
            if seen.insert(key.clone()) && self.db.announce_once(&key).await? {
                new.push(message);
            }
        }
        Ok(new)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_questions_the_author_asked() {
        assert!(asks("Hello Ann,\ncould you send it by Friday?\nBen"));
        assert!(asks("Is that “final?”"));
        assert!(!asks("Thanks, that works."));
        assert!(!asks("See https://example.org/page? for details"));
        assert!(!asks("Thanks!\n\nOn Monday, Ann wrote:\n> Could you?\nCould you?"));
    }

    #[test]
    fn a_picture_is_recognised_by_its_content() {
        assert_eq!(picture_type(b"\x89PNG\r\n"), Some("image/png"));
        assert_eq!(picture_type(b"<svg onload=alert(1)>"), None);
        assert_eq!(picture_type(b"MZ"), None);
    }
}
