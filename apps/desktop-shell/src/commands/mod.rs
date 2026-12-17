//! Thin command handlers: validate, call an application service, convert the error.

/// Commands that only pass their arguments to one service call.
macro_rules! mail_commands {
    ($($(#[$meta:meta])* $name:ident($($arg:ident: $type:ty),* $(,)?) -> $result:ty = |$mail:ident| $call:expr;)+) => {$(
        $(#[$meta])*
        #[tauri::command]
        pub async fn $name(
            state: tauri::State<'_, crate::state::AppState>,
            $($arg: $type),*
        ) -> Result<$result, crate::error::CommandError> {
            let $mail = state.mail()?;
            Ok($call.await?)
        }
    )+};
}

pub mod account_commands;
pub mod compose_commands;
pub mod file_commands;
pub mod mail_commands;
pub mod settings_commands;
pub mod system_commands;
pub mod update_commands;
pub mod workspace_commands;
