//! The worker of a POP3 account: downloads new messages and, if asked to, cleans up the server.

use std::{
    collections::HashSet,
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use velora_domain::{Account, AccountStatus, ActivityKind, MailboxRole, now_ms};
use velora_protocol_core::MailError;
use velora_protocol_pop3::{Listed, Pop3Session};
use velora_storage::StorageError;

use crate::{
    Event, MailChange, Result,
    connect::{CALL, DOWNLOAD, within},
    engine::{Context, Signals, recover},
    rules,
};

const INTERVAL: Duration = Duration::from_secs(5 * 60);
const DAY_MS: i64 = 86_400_000;

pub(crate) async fn run(context: Arc<Context>, account: Account, signals: Arc<Signals>) {
    let mut failures = 0;
    loop {
        signals.full.store(false, Ordering::Relaxed);
        context.set_status(&account.id, AccountStatus::Syncing { mailbox: String::new() });
        match collect(&context, &account).await {
            Ok(()) => {
                if std::mem::take(&mut failures) > 0 {
                    context.note(ActivityKind::SyncRecovered, &account.id, "").await;
                }
                context.set_status(&account.id, AccountStatus::Idle);
                tokio::select! {
                    () = tokio::time::sleep(INTERVAL) => {}
                    () = signals.sync.notified() => {}
                }
            }
            Err(error) => {
                recover(&context, &account.id, &signals, error, failures).await;
                failures += 1;
            }
        }
    }
}

async fn collect(context: &Context, account: &Account) -> Result<()> {
    let db = &context.db;
    let inbox = db
        .mailbox_with_role(&account.id, MailboxRole::Inbox)
        .await?
        .ok_or(StorageError::NotFound)?;
    let first_time = db.account(&account.id).await?.last_sync_at.is_none();
    let credentials = context.vault.credentials(account).await?;
    let mut session =
        within(CALL, Pop3Session::connect(&context.tls, &account.config.incoming, &credentials))
            .await?;
    context.connected(&account.id, false, Vec::new());
    let listed = within(CALL, session.list()).await?;
    let mut uidls = HashSet::new();
    if !listed.iter().all(|message| uidls.insert(message.uidl.as_str())) {
        return Err(MailError::Unsupported("unique message identifiers (UIDL)".into()).into());
    }

    let seen = db.pop3_seen(&account.id).await?;
    let stored = db.known_uids(&inbox.id).await?;
    let mut arrived = Vec::new();
    let new: Vec<&Listed> =
        listed.iter().filter(|message| !seen.contains_key(&message.uidl)).collect();
    // Newest first, so that recent mail is readable early.
    for message in new.into_iter().rev() {
        if !stored.contains(&message.uidl) {
            let raw = within(DOWNLOAD, session.download(message)).await?;
            let mut envelope = velora_message_parser::parse_headers(&raw);
            envelope.remote_uid.clone_from(&message.uidl);
            for id in db.messages_insert(&account.id, &inbox.id, &[envelope], !first_time).await? {
                context.store_raw(&id, raw.clone()).await?;
                arrived.push(id);
            }
            context.emit(Event::MailChanged(MailChange::Added));
        }
        db.pop3_mark_seen(&account.id, std::slice::from_ref(&message.uidl), now_ms()).await?;
    }

    if let Some(days) = account.config.delete_after_days {
        let before = now_ms() - i64::from(days) * DAY_MS;
        let seen = db.pop3_seen(&account.id).await?;
        for message in listed.iter().filter(|m| seen.get(&m.uidl).is_some_and(|at| *at <= before)) {
            within(CALL, session.delete(message)).await?;
        }
    }
    within(CALL, session.close()).await?;
    let left: Vec<String> =
        seen.into_keys().filter(|uidl| !uidls.contains(uidl.as_str())).collect();
    db.pop3_forget(&account.id, &left).await?;
    db.account_synced(&account.id, now_ms()).await?;

    context.note_arrivals(&account.id, arrived.len()).await;
    rules::announce(context, account, if first_time { Vec::new() } else { arrived }).await
}
