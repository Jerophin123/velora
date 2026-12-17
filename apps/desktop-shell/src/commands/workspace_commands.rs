//! Follow-ups, timeline, newsletters, attachments, people, diagnostics and the optional assistant.

use tauri::State;
use velora_app_core::{
    Services,
    assistant::{AssistantAnswer, AssistantStatus, AssistantTask, ChatTurn},
    mail::ActionResult,
    workspace::{AccountDiagnostics, AttachmentPreview, CleanUp, FollowUps, RulePreview},
};
use velora_domain::{
    AccountId, AttachmentEntry, AttachmentId, AttachmentRequest, FollowUp, FollowUpId,
    FollowUpKind, FollowUpSuggestion, InboxKind, MailStatistics, MessageId, Newsletter,
    PersonProfile, PersonSummary, Rule, RuleId, RuleRun, SenderPreference, StatisticsRequest,
    TimelineEntry, TimelineRequest,
};
use velora_settings::AppSettings;

use crate::{error::CommandError, state::AppState};

mail_commands! {
    follow_ups_list() -> FollowUps = |mail| mail.follow_ups();
    follow_ups_of(message: MessageId) -> Vec<FollowUp> = |mail| mail.follow_ups_of(&message);
    follow_up_set(message: MessageId, kind: FollowUpKind, due_at: i64, note: String) -> () =
        |mail| mail.follow_up_set(&message, kind, due_at, &note);
    follow_up_resolve(id: FollowUpId, done: bool) -> () = |mail| mail.follow_up_resolve(&id, done);
    follow_up_reschedule(id: FollowUpId, due_at: i64) -> () = |mail| mail.follow_up_reschedule(&id, due_at);
    follow_up_delete(id: FollowUpId) -> () = |mail| mail.follow_up_delete(&id);
    follow_up_dismiss(message: MessageId, kind: FollowUpKind) -> () = |mail| mail.follow_up_dismiss(&message, kind);
    follow_up_suggestions() -> Vec<FollowUpSuggestion> = |mail| mail.follow_up_suggestions();

    timeline_list(request: TimelineRequest) -> Vec<TimelineEntry> = |mail| mail.timeline(request);
    inbox_kinds() -> Vec<InboxKind> = |mail| mail.inbox_kinds();
    priority_unread() -> u32 = |mail| mail.priority_unread();

    mail_statistics(request: StatisticsRequest) -> MailStatistics = |mail| mail.statistics(request);
    assistant_read(id: MessageId) -> String = |mail| mail.assistant_read(&id);

    newsletters_list() -> Vec<Newsletter> = |mail| mail.newsletters();
    newsletter_links(sender: String) -> Vec<String> = |mail| mail.unsubscribe_links(&sender);
    newsletter_clean_up(sender: String, how: CleanUp) -> ActionResult = |mail| mail.newsletter_clean_up(&sender, how);

    attachments_list(request: AttachmentRequest) -> Vec<AttachmentEntry> = |mail| mail.attachments(request);
    attachment_preview(id: AttachmentId) -> AttachmentPreview = |mail| mail.attachment_preview(&id);

    people_list(search: String) -> Vec<PersonSummary> = |mail| mail.people(&search);
    person_get(email: String) -> PersonProfile = |mail| mail.person(&email);
    sender_preferences_list() -> Vec<SenderPreference> = |mail| mail.sender_preferences();
    sender_preference_save(preference: SenderPreference) -> () = |mail| mail.sender_preference_save(preference);

    rules_order(ids: Vec<RuleId>) -> () = |mail| mail.rules_order(&ids);
    rule_preview(rule: Rule) -> RulePreview = |mail| mail.rule_preview(&rule);
    rule_runs(rule: Option<RuleId>) -> Vec<RuleRun> = |mail| mail.rule_runs(rule.as_ref());

    account_diagnostics(id: AccountId) -> AccountDiagnostics = |mail| mail.account_diagnostics(&id);
}

async fn with_settings<'a>(
    state: &'a State<'_, AppState>,
) -> Result<(&'a Services, AppSettings), CommandError> {
    let application = state.application()?;
    Ok((application.mail(), application.settings().get().await?))
}

#[tauri::command]
pub async fn assistant_status(state: State<'_, AppState>) -> Result<AssistantStatus, CommandError> {
    let (mail, settings) = with_settings(&state).await?;
    Ok(mail.assistant_status(&settings).await?)
}

/// The key goes to the credential store and is never sent back.
#[tauri::command]
pub async fn assistant_key_set(
    state: State<'_, AppState>,
    key: Option<String>,
) -> Result<(), CommandError> {
    let (mail, settings) = with_settings(&state).await?;
    Ok(mail.assistant_key_set(&settings, key).await?)
}

#[tauri::command]
pub async fn assistant_models(state: State<'_, AppState>) -> Result<Vec<String>, CommandError> {
    let (mail, settings) = with_settings(&state).await?;
    Ok(mail.assistant_models(&settings).await?)
}

#[tauri::command]
pub async fn assistant_ask(
    state: State<'_, AppState>,
    task: AssistantTask,
) -> Result<AssistantAnswer, CommandError> {
    let (mail, settings) = with_settings(&state).await?;
    Ok(mail.assistant_ask(&settings, &task).await?)
}

#[tauri::command]
pub async fn assistant_chat(
    state: State<'_, AppState>,
    turns: Vec<ChatTurn>,
    abilities: String,
) -> Result<AssistantAnswer, CommandError> {
    let (mail, settings) = with_settings(&state).await?;
    Ok(mail.assistant_chat(&settings, &turns, &abilities).await?)
}
