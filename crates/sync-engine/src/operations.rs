//! Carrying out the journal.

use velora_protocol_core::{MailError, ServerFlag};
use velora_storage::{Operation, OperationKind};

use crate::{
    Event, MailChange, Result,
    connect::{CALL, DOWNLOAD, within},
    pass::Pass,
};

const BATCH: u32 = 500;

/// Carries out everything that is ready. Returns with an error only if the connection is unusable;
/// what the server refuses is recorded and skipped.
pub(crate) async fn run(pass: &mut Pass) -> Result<()> {
    loop {
        let db = pass.context.db.clone();
        let ready = db.operations_ready(&pass.account.id, BATCH).await?;
        if ready.is_empty() {
            return Ok(());
        }
        // Neighbours that differ only in the message become one command.
        for group in ready.chunk_by(|a, b| {
            a.kind == b.kind
                && a.mailbox_id == b.mailbox_id
                && a.target_id == b.target_id
                && a.kind != OperationKind::Append
        }) {
            let ids: Vec<i64> = group.iter().map(|operation| operation.id).collect();
            db.operations_start(&ids).await?;
            match carry_out(pass, group).await {
                Err(MailError::Refused(_)) if group.len() > 1 => {
                    for operation in group {
                        let one = std::slice::from_ref(operation);
                        let result = carry_out(pass, one).await;
                        settle(pass, one, result).await?;
                    }
                }
                result => settle(pass, group, result).await?,
            }
        }
    }
}

async fn settle(
    pass: &mut Pass,
    group: &[Operation],
    result: Result<std::collections::HashMap<String, String>, MailError>,
) -> Result<()> {
    let db = pass.context.db.clone();
    let moved = match result {
        Ok(moved) => moved,
        // A label the server cannot keep still works on this computer.
        Err(MailError::Unsupported(_) | MailError::Refused(_))
            if matches!(
                group[0].kind,
                OperationKind::Keyword { .. } | OperationKind::Forwarded
            ) =>
        {
            Default::default()
        }
        Err(error @ (MailError::Unsupported(_) | MailError::Refused(_))) => {
            tracing::warn!(account = %pass.account.id, kind = ?group[0].kind, %error, "an operation was refused");
            for operation in group {
                db.operation_refused(operation, &error.to_string()).await?;
                pass.stale.insert(operation.mailbox_id.clone());
            }
            pass.context.emit(Event::MailChanged(MailChange::Other));
            return Ok(());
        }
        Err(error) => return Err(error.into()),
    };
    for operation in group {
        let new_uid = moved.get(&operation.remote_uid).map(String::as_str);
        let gone = db.operation_done(&pass.account.id, operation, new_uid).await?;
        pass.context.remove_files(&gone).await;
        if new_uid.is_none()
            && let Some(target) = &operation.target_id
        {
            pass.stale.insert(target.clone());
        }
    }
    // Accounts show how many changes still wait.
    pass.context.emit(Event::AccountsChanged);
    Ok(())
}

/// Returns new identifiers by old ones, for moves and uploads.
async fn carry_out(
    pass: &mut Pass,
    group: &[Operation],
) -> Result<std::collections::HashMap<String, String>, MailError> {
    let first = &group[0];
    let db = pass.context.db.clone();
    let gone = || MailError::Refused("the mailbox no longer exists".into());
    let mailbox = db.stored_mailbox(&first.mailbox_id).await.map_err(|_| gone())?;
    let remote = mailbox.remote_id.clone().unwrap_or_default();
    let uids: Vec<String> = group.iter().map(|operation| operation.remote_uid.clone()).collect();
    let session = &mut pass.session;
    let flag = match &first.kind {
        OperationKind::Read { on } => (ServerFlag::Read, *on),
        OperationKind::Starred { on } => (ServerFlag::Starred, *on),
        OperationKind::Answered => (ServerFlag::Answered, true),
        OperationKind::Forwarded => (ServerFlag::Forwarded, true),
        OperationKind::Keyword { name, on } => (ServerFlag::Keyword(name.clone()), *on),
        OperationKind::Move => {
            let target = first.target_id.as_ref().ok_or_else(gone)?;
            let target = db.stored_mailbox(target).await.map_err(|_| gone())?;
            let target_remote = target.remote_id.unwrap_or_default();
            return within(DOWNLOAD, session.move_to(&remote, &uids, &target_remote)).await;
        }
        OperationKind::Delete => {
            within(CALL, session.delete(&remote, &uids)).await?;
            return Ok(Default::default());
        }
        OperationKind::Append => {
            // The outbox may still be storing it.
            drop(pass.signals.sent_copy.lock().await);
            // The answer to an earlier attempt may have been lost, so look before repeating it.
            if first.attempts > 0 {
                let read = Box::pin(pass.read_mailbox(&mailbox)).await;
                read.map_err(|error| match error {
                    crate::SyncError::Mail(error) => error,
                    crate::SyncError::Storage(error) => MailError::Protocol(error.to_string()),
                })?;
                if let Ok(Some((_, _, uid))) = db.message_location(&first.message_id).await {
                    return Ok([(String::new(), uid)].into());
                }
            }
            let path = pass.context.files.message(&first.message_id);
            let raw = pass.context.files.read(&path).await.map_err(|_| {
                MailError::Refused("the sent message is no longer on this computer".into())
            })?;
            let uid = within(DOWNLOAD, pass.session.append(&remote, &raw)).await?;
            return Ok(uid.map(|uid| (String::new(), uid)).into_iter().collect());
        }
    };
    within(CALL, session.set_flag(&remote, &uids, &flag.0, flag.1)).await?;
    Ok(Default::default())
}
