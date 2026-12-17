use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;
use velora_app_core::accounts::{AccountInfo, AccountSuggestion, ConnectionResult, SignInProof};
use velora_domain::{AccountConfig, AccountId, Identity, IdentityId, Protocol, Provider};

use crate::{error::CommandError, lifecycle, state::AppState};

mail_commands! {
    accounts_list() -> Vec<AccountInfo> = |mail| mail.accounts();
    account_suggest(email: String, provider: Option<Provider>, protocol: Option<Protocol>) -> AccountSuggestion =
        |mail| mail.account_suggest(&email, provider, protocol);
    account_check_new(config: AccountConfig, proof: SignInProof, outgoing_password: Option<String>) -> ConnectionResult =
        |mail| mail.account_check_new(&config, &proof, outgoing_password);
    account_add(config: AccountConfig, proof: SignInProof, outgoing_password: Option<String>, display_name: String) -> AccountInfo =
        |mail| mail.account_add(config, proof, outgoing_password, &display_name);
    account_update(id: AccountId, config: AccountConfig, proof: Option<SignInProof>, outgoing_password: Option<String>) -> () =
        |mail| mail.account_update(&id, config, proof, outgoing_password);
    account_check(id: AccountId) -> ConnectionResult = |mail| mail.account_check(&id);
    account_remove(id: AccountId) -> () = |mail| mail.account_remove(&id);
    account_make_default(id: AccountId) -> () = |mail| mail.account_make_default(&id);
    identity_save(identity: Identity) -> Identity = |mail| mail.identity_save(identity);
    identity_delete(id: IdentityId) -> () = |mail| mail.identity_delete(&id);
}

/// Opens the provider's sign-in page in the system browser.
#[tauri::command]
pub async fn sign_in_start(
    app: AppHandle,
    state: State<'_, AppState>,
    provider: Provider,
    email: String,
) -> Result<String, CommandError> {
    let started = state.mail()?.sign_in_start(provider, &email).await?;
    app.opener().open_url(&started.url, None::<&str>).map_err(|error| {
        tracing::error!(%error, "could not open the browser");
        CommandError::unavailable("Your web browser could not be opened.")
    })?;
    Ok(started.sign_in_id)
}

#[tauri::command]
pub async fn sign_in_finish(
    app: AppHandle,
    state: State<'_, AppState>,
    sign_in_id: String,
) -> Result<(), CommandError> {
    let finished = state.mail()?.sign_in_finish(&sign_in_id).await;
    // The person is looking at the browser now.
    lifecycle::focus_main_window(&app);
    Ok(finished?)
}

#[tauri::command]
pub fn sign_in_cancel(state: State<'_, AppState>) -> Result<(), CommandError> {
    state.mail()?.sign_in_cancel();
    Ok(())
}

#[tauri::command]
pub fn sync_now(
    state: State<'_, AppState>,
    account: Option<AccountId>,
) -> Result<(), CommandError> {
    state.mail()?.engine().sync_now(account.as_ref());
    Ok(())
}
