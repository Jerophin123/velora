//! Sending, one message at a time per account.

use std::{sync::Arc, time::Duration};

use tokio_util::sync::CancellationToken;
use velora_domain::{
    Account, AccountStatus, ActivityKind, Address, ComposeKind, Draft, DraftState, FollowUpKind,
    MailboxRole, now_ms,
};
use velora_protocol_core::{MailError, SendError};
use velora_storage::OperationKind;

use crate::{
    Event, MailChange, Result,
    connect::send,
    engine::{Context, Signals, backoff},
};

/// After this many temporary failures the person is asked.
const ATTEMPTS: u32 = 12;

pub(crate) async fn run(
    context: Arc<Context>,
    account: Account,
    signals: Arc<Signals>,
    cancel: CancellationToken,
) {
    // A new account does not know yet where copies of sent messages go.
    while context.db.stored_mailboxes(&account.id).await.is_ok_and(|known| known.is_empty()) {
        tokio::select! {
            () = cancel.cancelled() => return,
            () = signals.outbox.notified() => {}
            () = tokio::time::sleep(Duration::from_secs(1)) => {}
        }
    }
    loop {
        if let Err(error) = drain(&context, &account, &signals, &cancel).await {
            tracing::error!(account = %account.id, %error, "the outbox stopped");
        }
        let next = context.db.outbox_next(&account.id).await.ok().flatten();
        let wait = next.map_or(60_000, |at| (at - now_ms()).clamp(50, 60_000));
        tokio::select! {
            () = cancel.cancelled() => return,
            () = signals.outbox.notified() => {}
            () = tokio::time::sleep(Duration::from_millis(u64::try_from(wait).unwrap_or(60_000))) => {}
        }
    }
}

async fn drain(
    context: &Context,
    account: &Account,
    signals: &Signals,
    cancel: &CancellationToken,
) -> Result<()> {
    while !cancel.is_cancelled()
        && let Some((id, attempts)) = context.db.outbox_claim(&account.id, now_ms()).await?
    {
        context.emit(Event::OutboxChanged);
        let draft = context.db.draft(&id).await?;
        let path = context.files.outgoing(&id);
        let result = match context.files.read(&path).await {
            Ok(raw) => deliver(context, account, &draft, &raw).await.map(|()| raw),
            Err(error) => Err(SendError::NotSent(MailError::Refused(error.to_string()))),
        };
        match result {
            Ok(raw) => {
                tracing::info!(account = %account.id, "a message was sent");
                // First of all: from here on it must never be sent again.
                context.db.outbox_sent(&id).await?;
                if let Err(error) = file_copy(context, account, signals, &draft, raw).await {
                    tracing::error!(%error, "the copy of a sent message could not be stored");
                }
                context.files.remove(&path).await;
                for attachment in &draft.attachments {
                    context.files.remove(&context.files.draft_attachment(&attachment.id)).await;
                }
                // Retries move the time as well, so only the first attempt says what was planned.
                let planned = draft.send_at.unwrap_or(0) - draft.updated_at > 60_000;
                context.emit(Event::MessageSent {
                    scheduled: attempts == 1 && planned,
                    subject: draft.content.subject.clone(),
                });
                context.emit(Event::MailChanged(MailChange::Added));
                signals.full.store(true, std::sync::atomic::Ordering::Relaxed);
                signals.sync.notify_one();
            }
            Err(error) => {
                tracing::warn!(account = %account.id, attempts, %error, "a message was not sent");
                let (state, retry) = match &error {
                    SendError::Uncertain => (DraftState::Uncertain, None),
                    SendError::NotSent(reason) if reason.is_temporary() && attempts < ATTEMPTS => {
                        let delay =
                            i64::try_from(backoff(attempts - 1).as_millis()).unwrap_or(60_000);
                        (DraftState::Queued, Some(now_ms() + delay))
                    }
                    SendError::NotSent(reason) => {
                        if matches!(reason, MailError::Auth(_)) {
                            let message = reason.to_string();
                            context.set_status(&account.id, AccountStatus::NeedsAuth { message });
                        }
                        (DraftState::Failed, None)
                    }
                };
                context.db.outbox_settle(&id, state, &error.to_string(), retry).await?;
                if state != DraftState::Queued {
                    context
                        .note(ActivityKind::SendFailed, &account.id, &draft.content.subject)
                        .await;
                    context.emit(Event::SendFailed {
                        draft: id.clone(),
                        subject: draft.content.subject.clone(),
                        error: error.to_string(),
                    });
                }
            }
        }
        context.emit(Event::OutboxChanged);
    }
    Ok(())
}

async fn deliver(
    context: &Context,
    account: &Account,
    draft: &Draft,
    raw: &[u8],
) -> Result<(), SendError> {
    let identity = context
        .db
        .identity(&draft.content.identity_id)
        .await
        .map_err(|_| MailError::Refused("the identity to send from no longer exists".into()))?;
    let mut recipients: Vec<String> = Vec::new();
    for recipient in draft.content.recipients() {
        if !recipients.iter().any(|known| known.eq_ignore_ascii_case(&recipient.email)) {
            recipients.push(recipient.email.clone());
        }
    }
    for renewed in [false, true] {
        let credentials = context.vault.outgoing_credentials(account).await?;
        match send(&context.tls, account, credentials.as_ref(), &identity.email, &recipients, raw)
            .await
        {
            Err(SendError::NotSent(MailError::Auth(_)))
                if !renewed && context.vault.token_rejected(&account.id).await => {}
            result => return result,
        }
    }
    Err(MailError::Auth("the sign-in was rejected".into()).into())
}

async fn file_copy(
    context: &Context,
    account: &Account,
    signals: &Signals,
    draft: &Draft,
    raw: Vec<u8>,
) -> Result<()> {
    let db = &context.db;
    let guard = signals.sent_copy.lock().await;
    let mut stored = None;
    if let Some(sent) = db.mailbox_with_role(&account.id, MailboxRole::Sent).await? {
        let mut envelope = velora_message_parser::parse_headers(&raw);
        envelope.remote_uid = format!("local-{}", draft.id);
        envelope.flags.read = true;
        envelope.bcc.clone_from(&draft.content.bcc);
        let upload = account.config.protocol == velora_domain::Protocol::Imap
            && !velora_provider_integrations::server_keeps_sent_copy(&account.config);
        if let Some(id) = db.local_copy_insert(&account.id, &sent.id, &envelope, upload).await? {
            context.store_raw(&id, raw).await?;
            stored = Some(id);
        }
    }
    drop(guard);
    if let Some(source) = &draft.source_id {
        let kind = match draft.kind {
            ComposeKind::Reply | ComposeKind::ReplyAll => Some(OperationKind::Answered),
            ComposeKind::Forward => Some(OperationKind::Forwarded),
            ComposeKind::New => None,
        };
        if let Some(kind) = kind {
            db.flag_set(std::slice::from_ref(source), &kind).await?;
        }
    }
    match &stored {
        // Storing the copy has counted its recipients already.
        Some(id) => {
            if let Some(due_at) = draft.content.follow_up_at {
                db.follow_up_set(id, FollowUpKind::Reply, due_at, "").await?;
                context.follow_ups.notify_one();
                context.emit(Event::FollowUpsChanged);
            }
        }
        None => {
            let people: Vec<Address> = draft.content.recipients().cloned().collect();
            db.correspondents_add(&people).await?;
        }
    }
    Ok(())
}
