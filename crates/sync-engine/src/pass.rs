//! The worker of an IMAP or JMAP account.

use std::{
    collections::{HashMap, HashSet},
    sync::{Arc, atomic::Ordering},
    time::{Duration, Instant},
};

use velora_domain::{
    Account, AccountStatus, ActivityKind, ListInfo, MailboxId, MailboxRole, MessageId, now_ms,
};
use velora_protocol_core::{MailError, MailSession};
use velora_storage::StoredMailbox;

use crate::{
    Event, MailChange, Result, SyncError,
    connect::{CALL, DOWNLOAD, open, within},
    engine::{Context, Signals, recover},
    operations, rules, sorting,
};

/// How often mailboxes other than the inbox are read.
const FULL_INTERVAL: Duration = Duration::from_secs(5 * 60);
const ENVELOPES: usize = 200;
const BODIES: u32 = 20;
/// Larger messages are downloaded when opened.
const MAX_AUTOMATIC: u64 = 25 * 1024 * 1024;
const DAY_MS: i64 = 86_400_000;

pub(crate) struct Pass {
    pub context: Arc<Context>,
    pub account: Account,
    pub signals: Arc<Signals>,
    pub session: Box<dyn MailSession>,
    /// Mailboxes that received messages whose new identifier is not known yet.
    pub stale: HashSet<MailboxId>,
}

pub(crate) async fn run(context: Arc<Context>, account: Account, signals: Arc<Signals>) {
    let mut failures = 0;
    let mut renewed = false;
    loop {
        let started = Instant::now();
        let Err(error) = connected(&context, &account, &signals, failures > 0).await;
        // A connection that worked for a while starts the count again.
        if started.elapsed() > Duration::from_secs(60) {
            (failures, renewed) = (0, false);
        }
        if matches!(error, SyncError::Mail(MailError::Auth(_)))
            && !renewed
            && context.vault.token_rejected(&account.id).await
        {
            renewed = true;
            continue;
        }
        recover(&context, &account.id, &signals, error, failures).await;
        failures += 1;
    }
}

async fn connected(
    context: &Arc<Context>,
    account: &Account,
    signals: &Arc<Signals>,
    mut again: bool,
) -> Result<std::convert::Infallible> {
    context.set_status(&account.id, AccountStatus::Connecting { again });
    context.db.operations_requeue(&account.id).await?;
    let credentials = context.vault.credentials(account).await?;
    let session = open(&context.tls, &account.config, &credentials).await?;
    context.connected(&account.id, session.pushes(), session.capabilities());
    let mut pass = Pass {
        context: context.clone(),
        account: account.clone(),
        signals: signals.clone(),
        session,
        stale: HashSet::new(),
    };
    signals.full.store(true, Ordering::Relaxed);
    let mut last_full = Instant::now();
    loop {
        operations::run(&mut pass).await?;
        if signals.full.swap(false, Ordering::Relaxed) || last_full.elapsed() >= FULL_INTERVAL {
            pass.read_all().await?;
            last_full = Instant::now();
        } else {
            pass.read_some().await?;
        }
        // Rules and the person may have added something meanwhile.
        operations::run(&mut pass).await?;
        pass.read_stale().await?;
        context.db.account_synced(&account.id, now_ms()).await?;
        // Up to date means exactly that: nothing is left to read, and no request came meanwhile.
        if !signals.full.load(Ordering::Relaxed) {
            context.set_status(&account.id, AccountStatus::Idle);
        }
        if std::mem::take(&mut again) {
            context.note(ActivityKind::SyncRecovered, &account.id, "").await;
        }
        sorting::run(context).await?;

        let inbox = context.db.mailbox_with_role(&account.id, MailboxRole::Inbox).await?;
        let inbox = inbox.and_then(|mailbox| mailbox.remote_id).unwrap_or_else(|| "INBOX".into());
        let rest = FULL_INTERVAL.saturating_sub(last_full.elapsed()).max(Duration::from_secs(1));
        let waiting = Instant::now();
        within(rest + CALL, pass.session.wait(&inbox, rest, &signals.sync)).await?;
        // A server that reports changes without end must not keep this computer busy.
        if waiting.elapsed() < Duration::from_millis(250) {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }
}

impl Pass {
    async fn read_all(&mut self) -> Result<()> {
        self.status("");
        let remote = within(CALL, self.session.mailboxes()).await?;
        if remote.is_empty() {
            // No real account is empty. Believing it would delete everything stored here.
            return Err(MailError::Protocol("the server listed no mailboxes".into()).into());
        }
        let gone = self.context.db.mailboxes_replace(&self.account.id, &remote).await?;
        self.context.remove_files(&gone).await;
        self.context.emit(Event::MailChanged(MailChange::Mailboxes));
        self.signals.outbox.notify_one();

        let mut mailboxes = self.context.db.stored_mailboxes(&self.account.id).await?;
        mailboxes.sort_by_key(|mailbox| match mailbox.role {
            Some(MailboxRole::Inbox) => 0,
            Some(MailboxRole::Sent | MailboxRole::Drafts) => 1,
            None | Some(MailboxRole::Archive) => 2,
            Some(MailboxRole::All) => 3,
            Some(MailboxRole::Junk | MailboxRole::Trash) => 4,
        });
        for mailbox in &mailboxes {
            let arrived = self.read_mailbox(mailbox).await?;
            if mailbox.role == Some(MailboxRole::Inbox) {
                // The newest messages become readable before everything else is listed.
                self.read_bodies(Some(BODIES)).await?;
                self.announce(arrived).await?;
            }
            operations::run(self).await?;
        }
        self.read_headers().await?;
        self.read_bodies(None).await
    }

    /// Reads the headers that decide the kind of mail, for messages that an older version stored
    /// without them and that are too old to be downloaded.
    async fn read_headers(&mut self) -> Result<()> {
        loop {
            let db = self.context.db.clone();
            let missing = db.headers_missing(&self.account.id, ENVELOPES as u32).await?;
            let Some((_, first, _)) = missing.first() else { return Ok(()) };
            let mailbox = db.stored_mailbox(first).await?;
            let here: Vec<_> = missing.iter().filter(|(_, id, _)| *id == mailbox.id).collect();
            let remote = mailbox.remote_id.unwrap_or_default();
            let uids: Vec<String> = here.iter().map(|(_, _, uid)| uid.clone()).collect();
            let envelopes = within(DOWNLOAD, self.session.envelopes(&remote, &uids)).await?;
            let mut lists: HashMap<String, ListInfo> = envelopes
                .into_iter()
                .map(|envelope| (envelope.remote_uid, envelope.list))
                .collect();
            // One that the server no longer has says nothing, and is not asked for again.
            let lists: Vec<_> = here
                .iter()
                .map(|(id, _, uid)| (id.clone(), lists.remove(uid).unwrap_or_default()))
                .collect();
            db.headers_save(&lists).await?;
            sorting::run(&self.context).await?;
        }
    }

    /// The inbox, and anything that operations have touched.
    async fn read_some(&mut self) -> Result<()> {
        let inbox = self.context.db.mailbox_with_role(&self.account.id, MailboxRole::Inbox).await?;
        if let Some(inbox) = inbox {
            let arrived = self.read_mailbox(&inbox).await?;
            self.read_bodies(None).await?;
            self.announce(arrived).await?;
        }
        Ok(())
    }

    async fn read_stale(&mut self) -> Result<()> {
        for id in std::mem::take(&mut self.stale) {
            let mailbox = self.context.db.stored_mailbox(&id).await?;
            self.read_mailbox(&mailbox).await?;
        }
        Ok(())
    }

    fn status(&self, mailbox: &str) {
        let status = AccountStatus::Syncing { mailbox: mailbox.to_owned() };
        self.context.set_status(&self.account.id, status);
    }

    /// Brings one mailbox up to date. Returns messages that arrived since the last time.
    pub(crate) async fn read_mailbox(&mut self, mailbox: &StoredMailbox) -> Result<Vec<MessageId>> {
        let Some(remote) = &mailbox.remote_id else { return Ok(Vec::new()) };
        let signals = self.signals.clone();
        let _guard = match mailbox.role {
            Some(MailboxRole::Sent) => Some(signals.sent_copy.lock().await),
            _ => None,
        };
        let db = self.context.db.clone();
        // It may have been read since `mailbox` was loaded.
        let state = db.stored_mailbox(&mailbox.id).await?.sync_state;
        let known = db.known_uids(&mailbox.id).await?;
        let changes =
            within(DOWNLOAD, self.session.changes(remote, state.as_deref(), &known)).await?;
        if changes.reset {
            tracing::info!(account = %self.account.id, "a mailbox was renumbered and is read again");
            db.mailbox_forget_uids(&mailbox.id).await?;
        }
        let gone = db.locations_remove(&self.account.id, &mailbox.id, &changes.gone).await?;
        self.context.remove_files(&gone).await;
        let changed = db.flags_apply(&mailbox.id, &changes.flags).await?;
        if !changes.gone.is_empty() {
            self.context.emit(Event::MailChanged(MailChange::Removed));
        }
        if changed > 0 {
            self.context.emit(Event::MailChanged(MailChange::Flags));
        }

        // Everything in an account that was just added is old news.
        let fresh = mailbox.role == Some(MailboxRole::Inbox) && state.is_some() && !changes.reset;
        let mut arrived = Vec::new();
        for uids in changes.new.chunks(ENVELOPES) {
            self.status(&mailbox.path);
            let envelopes = within(DOWNLOAD, self.session.envelopes(remote, uids)).await?;
            let added =
                db.messages_insert(&self.account.id, &mailbox.id, &envelopes, fresh).await?;
            if fresh {
                arrived.extend(added);
            }
            self.context.emit(Event::MailChanged(MailChange::Added));
        }
        let gone = db.locations_settle(&self.account.id, &mailbox.id).await?;
        self.context.remove_files(&gone).await;
        db.mailbox_set_sync_state(&mailbox.id, &changes.state).await?;
        Ok(arrived)
    }

    /// Downloads the content of recent messages, newest first.
    async fn read_bodies(&mut self, limit: Option<u32>) -> Result<()> {
        let since = now_ms() - i64::from(self.account.config.sync_days) * DAY_MS;
        loop {
            let db = self.context.db.clone();
            let missing = db
                .bodies_missing(&self.account.id, since, MAX_AUTOMATIC, limit.unwrap_or(BODIES))
                .await?;
            if missing.is_empty() {
                return Ok(());
            }
            for (id, mailbox, uid) in missing {
                self.status("");
                let mailbox = db.stored_mailbox(&mailbox).await?;
                let remote = mailbox.remote_id.unwrap_or_default();
                match within(DOWNLOAD, self.session.raw(&remote, &uid)).await? {
                    Some(raw) => self.context.store_raw(&id, raw).await?,
                    None => {
                        let gone =
                            db.locations_remove(&self.account.id, &mailbox.id, &[uid]).await?;
                        self.context.remove_files(&gone).await;
                    }
                }
            }
            self.context.emit(Event::MailChanged(MailChange::Content));
            if limit.is_some() {
                return Ok(());
            }
            operations::run(self).await?;
        }
    }

    async fn announce(&mut self, arrived: Vec<MessageId>) -> Result<()> {
        self.context.note_arrivals(&self.account.id, arrived.len()).await;
        rules::announce(&self.context, &self.account, arrived).await
    }
}
