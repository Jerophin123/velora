//! # velora-desktop-shell
//!
//! **Responsibility:** the Tauri layer. Starts the application core, owns the window, tray and
//! dialogs, and exposes a typed command and event surface to the interface. It holds no business
//! logic.

mod commands;
mod error;
mod events;
mod lifecycle;
mod message_frame;
mod state;
mod tray;

use std::process::ExitCode;

use commands::{
    account_commands as account, compose_commands as compose, file_commands as file,
    mail_commands as mail, settings_commands as settings, system_commands as system,
    update_commands as update, workspace_commands as workspace,
};
use tauri::RunEvent;

pub fn run() -> ExitCode {
    let data_dir = lifecycle::data_dir_override();

    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![lifecycle::HIDDEN]),
        ));
    // An overridden data directory is an isolated profile: it may run next to the normal one, and
    // must not read or write the normal profile's window position.
    if data_dir.is_none() {
        builder = builder
            .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
                lifecycle::focus_main_window(app);
            }))
            .plugin(lifecycle::window_state_plugin());
    }

    #[cfg_attr(not(feature = "test-support"), expect(unused_mut))]
    let mut context = tauri::generate_context!();
    #[cfg(feature = "test-support")]
    update::use_test_address(context.config_mut());

    let app = builder
        .register_asynchronous_uri_scheme_protocol(message_frame::SCHEME, message_frame::serve)
        .invoke_handler(tauri::generate_handler![
            account::account_add,
            account::account_check,
            account::account_check_new,
            account::account_make_default,
            account::account_remove,
            account::account_suggest,
            account::account_update,
            account::accounts_list,
            account::identity_delete,
            account::identity_save,
            account::sign_in_cancel,
            account::sign_in_finish,
            account::sign_in_start,
            account::sync_now,
            compose::draft_attach,
            compose::draft_attach_dropped,
            compose::draft_create,
            compose::draft_delete,
            compose::draft_detach,
            compose::draft_get,
            compose::draft_save,
            compose::draft_send,
            compose::draft_unsend,
            compose::drafts_list,
            file::attachment_save,
            file::attachments_save,
            file::backup_create,
            file::backup_restore,
            file::key_export,
            file::key_import,
            file::message_save,
            mail::addresses_suggest,
            mail::contact_delete,
            mail::contact_save,
            mail::contacts_list,
            mail::conversation_get,
            mail::integrity_check,
            mail::key_delete,
            mail::key_generate,
            mail::keys_list,
            mail::label_create,
            mail::label_delete,
            mail::label_rename,
            mail::labels_list,
            mail::mailbox_create,
            mail::mailbox_delete,
            mail::mailbox_empty,
            mail::mailbox_mark_read,
            mail::mailbox_rename,
            mail::mailboxes_list,
            mail::message_fetch,
            mail::message_headers,
            mail::message_open,
            mail::messages_act,
            mail::messages_list,
            mail::refused_clear,
            mail::rule_delete,
            mail::rule_save,
            mail::rules_list,
            mail::sender_trust,
            mail::senders_trusted,
            mail::storage_report,
            settings::autostart_get,
            settings::autostart_set,
            settings::settings_get,
            settings::settings_reset,
            settings::settings_update,
            workspace::account_diagnostics,
            workspace::assistant_ask,
            workspace::assistant_chat,
            workspace::assistant_key_set,
            workspace::assistant_models,
            workspace::assistant_read,
            workspace::assistant_status,
            workspace::attachment_preview,
            workspace::attachments_list,
            workspace::follow_up_delete,
            workspace::follow_up_dismiss,
            workspace::follow_up_reschedule,
            workspace::follow_up_resolve,
            workspace::follow_up_set,
            workspace::follow_up_suggestions,
            workspace::follow_ups_list,
            workspace::follow_ups_of,
            workspace::newsletter_clean_up,
            workspace::newsletter_links,
            workspace::newsletters_list,
            workspace::people_list,
            workspace::person_get,
            workspace::mail_statistics,
            workspace::priority_unread,
            workspace::inbox_kinds,
            workspace::rule_preview,
            workspace::rule_runs,
            workspace::rules_order,
            workspace::sender_preference_save,
            workspace::sender_preferences_list,
            workspace::timeline_list,
            system::link_open,
            system::notice_state,
            system::notice_test,
            system::notice_settings_open,
            system::system_status,
            update::update_check,
            update::update_install,
        ])
        .on_window_event(lifecycle::window_event)
        .setup(move |app| {
            lifecycle::start(app, data_dir)?;
            #[cfg(feature = "test-support")]
            update::install_for_test(app.handle());
            Ok(())
        })
        .build(context);

    match app {
        Ok(app) => {
            app.run(|handle, event| match event {
                RunEvent::Exit => lifecycle::stop(handle),
                #[cfg(target_os = "macos")]
                RunEvent::Reopen { .. } => lifecycle::focus_main_window(handle),
                _ => {}
            });
            ExitCode::SUCCESS
        }
        Err(error) => {
            tracing::error!(%error, "could not start the desktop shell");
            ExitCode::FAILURE
        }
    }
}
