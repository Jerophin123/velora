use tauri::{AppHandle, State};
use velora_domain::{
    AccountId, AttachmentId, ComposeKind, Draft, DraftContent, DraftId, MessageId,
};

use crate::{commands::file_commands, error::CommandError, state::AppState};

mail_commands! {
    draft_create(kind: ComposeKind, source: Option<MessageId>, account: Option<AccountId>, when: String) -> Draft =
        |mail| mail.draft_create(kind, source.as_ref(), account.as_ref(), &when);
    drafts_list() -> Vec<Draft> = |mail| mail.drafts();
    draft_get(id: DraftId) -> Draft = |mail| mail.draft(&id);
    draft_save(id: DraftId, content: DraftContent) -> Draft = |mail| mail.draft_save(&id, content);
    draft_detach(id: DraftId, attachment: AttachmentId) -> Draft = |mail| mail.draft_detach(&id, &attachment);
    draft_delete(id: DraftId) -> () = |mail| mail.draft_delete(&id);
    draft_send(id: DraftId, send_at: Option<i64>) -> () = |mail| mail.draft_send(&id, send_at);
    draft_unsend(id: DraftId) -> Draft = |mail| mail.draft_unsend(&id);
}

/// Lets the person choose files and attaches them.
#[tauri::command]
pub async fn draft_attach(
    app: AppHandle,
    state: State<'_, AppState>,
    id: DraftId,
) -> Result<Draft, CommandError> {
    let files = file_commands::choose_files(&app).await;
    Ok(state.mail()?.draft_attach(&id, &files).await?)
}

/// Attaches the files that were dropped on the window last.
#[tauri::command]
pub async fn draft_attach_dropped(
    state: State<'_, AppState>,
    id: DraftId,
) -> Result<Draft, CommandError> {
    let files = state.take_dropped();
    Ok(state.mail()?.draft_attach(&id, &files).await?)
}
