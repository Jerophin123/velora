use std::{
    collections::HashMap,
    pin::Pin,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use tokio::{
    sync::{Notify, broadcast},
    task::JoinHandle,
};
use tokio_util::sync::CancellationToken;
use velora_auth::Vault;
use velora_domain::{
    Account, AccountId, AccountStatus, ActivityKind, MailboxId, MessageId, PrioritySignals,
    Protocol, now_ms,
};
use velora_protocol_core::{MailError, MailSession, Tls};
use velora_storage::{Database, FileStore, StorageError};

use crate::{
    Event, MailChange, Result, SyncError,
    connect::{CALL, DOWNLOAD, open, within},
    outbox, pass, pop3, sorting,
};

/// What is known about an account's connection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountHealth {
    /// When the current or last connection was made.
    pub connected_at: Option<i64>,
    /// The server reports changes by itself. Otherwise VELORA asks at intervals.
    pub pushes: bool,
    pub capabilities: Vec<String>,
    pub last_error: Option<(i64, String)>,
    /// Failed attempts since the last success.
    pub failures: u32,
}

/// Shared by every worker.
pub(crate) struct Context {
    pub db: Database,
    pub files: FileStore,
    pub vault: Vault,
    pub tls: Tls,
    pub events: broadcast::Sender<Event>,
    statuses: Mutex<HashMap<AccountId, AccountStatus>>,
    health: Mutex<HashMap<AccountId, AccountHealth>>,
    signals: Mutex<PrioritySignals>,
    /// Held while messages are sorted.
    pub sorting: tokio::sync::Mutex<()>,
    /// The next reminder may have changed.
    pub follow_ups: Notify,
}

impl Context {
    pub fn emit(&self, event: Event) {
        // Nobody listening is fine.
        let _ = self.events.send(event);
    }

    pub fn set_status(&self, account: &AccountId, status: AccountStatus) {
        let previous = lock(&self.statuses).insert(account.clone(), status.clone());
        if previous.as_ref() != Some(&status) {
            self.emit(Event::Status { account: account.clone(), status });
        }
    }

    pub fn signals(&self) -> PrioritySignals {
        *lock(&self.signals)
    }

    pub fn connected(&self, account: &AccountId, pushes: bool, capabilities: Vec<String>) {
        let health = AccountHealth {
            connected_at: Some(now_ms()),
            pushes,
            capabilities,
            ..Default::default()
        };
        lock(&self.health).insert(account.clone(), health);
    }

    /// Remembers an event for the timeline. Failing to do so must not stop anything.
    pub async fn note(&self, kind: ActivityKind, account: &AccountId, detail: &str) {
        if let Err(error) = self.db.activity_add(kind, Some(account), detail).await {
            tracing::warn!(%error, "an event could not be recorded");
        }
    }

    pub async fn note_arrivals(&self, account: &AccountId, count: usize) {
        if count > 0 {
            self.note(ActivityKind::SyncCompleted, account, &count.to_string()).await;
        }
    }

    /// Stores a downloaded message: the file first, then its content in the database.
    pub async fn store_raw(&self, id: &MessageId, raw: Vec<u8>) -> Result<()> {
        self.files.write(&self.files.message(id), &raw).await?;
        let body = tokio::task::spawn_blocking(move || velora_message_parser::parse_body(&raw))
            .await
            .unwrap_or_default();
        self.db.body_save(id, &body).await?;
        Ok(())
    }

    pub async fn remove_files(&self, messages: &[MessageId]) {
        for id in messages {
            self.files.remove(&self.files.message(id)).await;
        }
    }
}

pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// One request on an open session. Boxed, because the compiler cannot yet prove that the futures
/// of async closures may move between threads.
type Call<'s, T> = Pin<Box<dyn Future<Output = Result<T, MailError>> + Send + 's>>;

/// How a worker is spoken to.
#[derive(Default)]
pub(crate) struct Signals {
    /// Something to do: an operation, or a request to sync.
    pub sync: Notify,
    /// The outbox has something new.
    pub outbox: Notify,
    /// Read every mailbox, not only the inbox.
    pub full: AtomicBool,
    /// Held while the copy of a sent message is stored, and while the sent mailbox is compared
    /// with the server, which would otherwise remove a half-stored copy.
    pub sent_copy: tokio::sync::Mutex<()>,
}

struct Worker {
    signals: Arc<Signals>,
    cancel: CancellationToken,
    tasks: Vec<JoinHandle<()>>,
    /// A second connection for what the person is waiting for, so that it never queues behind a
    /// long download.
    foreground: Arc<tokio::sync::Mutex<Option<Box<dyn MailSession>>>>,
}

/// Runs a worker for every account. Cloning is cheap.
#[derive(Clone)]
pub struct Engine {
    context: Arc<Context>,
    workers: Arc<Mutex<HashMap<AccountId, Worker>>>,
    snooze: Arc<Notify>,
    cancel: CancellationToken,
}

impl Engine {
    pub fn new(db: Database, files: FileStore, vault: Vault, tls: Tls) -> Self {
        let context = Context {
            db,
            files,
            vault,
            tls,
            events: broadcast::channel(256).0,
            statuses: Mutex::default(),
            health: Mutex::default(),
            signals: Mutex::default(),
            sorting: tokio::sync::Mutex::default(),
            follow_ups: Notify::default(),
        };
        Self {
            context: Arc::new(context),
            workers: Arc::default(),
            snooze: Arc::default(),
            cancel: CancellationToken::new(),
        }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<Event> {
        self.context.events.subscribe()
    }

    /// Tells everyone that stored mail changed.
    pub fn notify_changed(&self) {
        self.context.emit(Event::MailChanged(MailChange::Other));
    }

    pub fn notify_accounts(&self) {
        self.context.emit(Event::AccountsChanged);
    }

    /// Follow-ups were changed by the person.
    pub fn follow_ups_changed(&self) {
        self.context.follow_ups.notify_one();
        self.context.emit(Event::FollowUpsChanged);
    }

    /// Chooses the signals for priority. The first call does not sort anything again.
    pub fn set_priority_signals(&self, signals: PrioritySignals) {
        *lock(&self.context.signals) = signals;
    }

    /// Sorts messages whose category has to be decided again.
    pub fn sort(&self) {
        let context = self.context.clone();
        tokio::spawn(async move { sorting::run_all(&context).await });
    }

    /// Like [`Self::sort`], but waits for the newest messages.
    pub async fn sort_now(&self) -> Result<()> {
        if sorting::run(&self.context).await? {
            self.sort();
        }
        Ok(())
    }

    pub fn health(&self, account: &AccountId) -> AccountHealth {
        lock(&self.context.health).get(account).cloned().unwrap_or_default()
    }

    /// Starts all accounts and the clocks. Call once, inside the runtime.
    pub async fn start(&self) -> Result<()> {
        let uncertain = self.context.db.outbox_recover().await?;
        if uncertain > 0 {
            tracing::warn!(uncertain, "messages were being sent when the application last stopped");
        }
        for account in self.context.db.accounts().await? {
            self.start_account(account);
        }
        tokio::spawn(self.clone().snooze_clock());
        tokio::spawn(self.clone().follow_up_clock());
        self.sort();
        let engine = self.clone();
        tokio::spawn(async move {
            engine.clean_up().await;
            if let Err(error) = engine.context.db.activity_prune().await {
                tracing::warn!(%error, "old events could not be removed");
            }
        });
        Ok(())
    }

    /// Deletes message files left over from a deletion that was interrupted.
    pub async fn clean_up(&self) {
        let (db, files) = (&self.context.db, &self.context.files);
        let clean = async {
            let candidates = files.orphans(&db.message_ids().await?).await;
            if candidates.is_empty() {
                return Ok(());
            }
            // A message is stored before its file, so one that is unknown now has no row.
            let known = db.message_ids().await?;
            let gone: Vec<_> =
                candidates.into_iter().filter(|id| !known.contains(id.as_str())).collect();
            tracing::info!(removed = gone.len(), "removed message files that belong to nothing");
            self.context.remove_files(&gone).await;
            Ok::<_, StorageError>(())
        };
        if let Err(error) = clean.await {
            tracing::warn!(%error, "could not look for leftover files");
        }
    }

    /// Starts an account's worker, replacing a running one.
    pub fn start_account(&self, account: Account) {
        let id = account.id.clone();
        self.stop_account(&id);
        if self.cancel.is_cancelled() {
            return;
        }
        let signals = Arc::new(Signals::default());
        signals.full.store(true, Ordering::Relaxed);
        let cancel = self.cancel.child_token();
        self.context.set_status(&id, AccountStatus::Connecting { again: false });
        let run = |work: futures_task::BoxedTask| {
            let cancel = cancel.clone();
            // Stopping drops the work where it stands. Everything it stores is transactional, and
            // the journal repeats whatever was not confirmed.
            tokio::spawn(async move {
                cancel.run_until_cancelled(work).await;
            })
        };
        let sync: futures_task::BoxedTask = if account.config.protocol == Protocol::Pop3 {
            Box::pin(pop3::run(self.context.clone(), account.clone(), signals.clone()))
        } else {
            Box::pin(pass::run(self.context.clone(), account.clone(), signals.clone()))
        };
        // This one stops by itself, so that a message that is being sent is finished.
        let outbox = outbox::run(self.context.clone(), account, signals.clone(), cancel.clone());
        let tasks = vec![run(sync), tokio::spawn(outbox)];
        let worker = Worker { signals, cancel, tasks, foreground: Arc::default() };
        lock(&self.workers).insert(id, worker);
    }

    pub fn stop_account(&self, id: &AccountId) {
        if let Some(worker) = lock(&self.workers).remove(id) {
            worker.cancel.cancel();
        }
        lock(&self.context.statuses).remove(id);
        lock(&self.context.health).remove(id);
    }

    /// Stops everything and waits until no work is left, or gives up after a few seconds.
    pub async fn shutdown(&self) {
        self.cancel.cancel();
        let tasks: Vec<_> =
            lock(&self.workers).drain().flat_map(|(_, worker)| worker.tasks).collect();
        let all = async {
            for task in tasks {
                let _ = task.await;
            }
        };
        if tokio::time::timeout(Duration::from_secs(5), all).await.is_err() {
            tracing::warn!("a worker did not stop in time");
        }
    }

    /// Reads all mailboxes now, of one account or of all.
    pub fn sync_now(&self, account: Option<&AccountId>) {
        for (id, worker) in &*lock(&self.workers) {
            if account.is_none_or(|wanted| wanted == id) {
                worker.signals.full.store(true, Ordering::Relaxed);
                worker.signals.sync.notify_one();
                worker.signals.outbox.notify_one();
            }
        }
    }

    /// Carries out new operations in the journal.
    pub fn operations_added(&self) {
        for worker in lock(&self.workers).values() {
            worker.signals.sync.notify_one();
        }
    }

    pub fn outbox_changed(&self, account: &AccountId) {
        if let Some(worker) = lock(&self.workers).get(account) {
            worker.signals.outbox.notify_one();
        }
        self.context.emit(Event::OutboxChanged);
    }

    pub fn snooze_changed(&self) {
        self.snooze.notify_one();
    }

    pub fn statuses(&self) -> HashMap<AccountId, AccountStatus> {
        lock(&self.context.statuses).clone()
    }

    /// Runs something on the account's second connection, connecting if needed. A connection that
    /// turns out to be dead is replaced once.
    async fn foreground<T>(
        &self,
        id: &AccountId,
        limit: Duration,
        work: impl for<'s> Fn(&'s mut dyn MailSession) -> Call<'s, T>,
    ) -> Result<T> {
        let slot = lock(&self.workers).get(id).map(|worker| worker.foreground.clone());
        let slot = slot.ok_or(StorageError::NotFound)?;
        let mut slot = slot.lock().await;
        for fresh in [false, true] {
            if slot.is_none() {
                let account = self.context.db.account(id).await?;
                let credentials = self.context.vault.credentials(&account).await?;
                match open(&self.context.tls, &account.config, &credentials).await {
                    Ok(session) => *slot = Some(session),
                    Err(MailError::Auth(_))
                        if !fresh && self.context.vault.token_rejected(id).await =>
                    {
                        continue;
                    }
                    Err(error) => return Err(error.into()),
                }
            }
            let Some(session) = slot.as_mut() else { continue };
            match within(limit, work(&mut **session)).await {
                Err(error) if error.is_temporary() => {
                    *slot = None;
                    if fresh {
                        return Err(error.into());
                    }
                }
                other => return Ok(other?),
            }
        }
        Err(MailError::Network("the connection was lost".into()).into())
    }

    /// Downloads a message's content now, if it is not stored yet.
    pub async fn fetch_body(&self, id: &MessageId) -> Result<()> {
        let location = self.context.db.message_location(id).await?;
        let Some((account, mailbox, uid)) = location else {
            return Err(
                MailError::Refused("the message has not arrived on the server yet".into()).into()
            );
        };
        let mailbox = self.context.db.stored_mailbox(&mailbox).await?;
        let remote = mailbox.remote_id.unwrap_or_default();
        let raw = self
            .foreground(&account, DOWNLOAD, |session| {
                let (remote, uid) = (remote.clone(), uid.clone());
                Box::pin(async move { session.raw(&remote, &uid).await })
            })
            .await?
            .ok_or_else(|| MailError::Refused("the message is no longer on the server".into()))?;
        self.context.store_raw(id, raw).await?;
        self.context.emit(Event::MailChanged(MailChange::Content));
        Ok(())
    }

    pub async fn create_mailbox(&self, account: &AccountId, path: &str) -> Result<()> {
        self.foreground(account, CALL, |session| {
            let path = path.to_owned();
            Box::pin(async move { session.create_mailbox(&path).await })
        })
        .await?;
        self.sync_now(Some(account));
        Ok(())
    }

    pub async fn rename_mailbox(&self, id: &MailboxId, path: &str) -> Result<()> {
        let mailbox = self.context.db.stored_mailbox(id).await?;
        let remote = mailbox.remote_id.unwrap_or_default();
        let renamed = self
            .foreground(&mailbox.account_id, CALL, |session| {
                let (remote, path) = (remote.clone(), path.to_owned());
                Box::pin(async move { session.rename_mailbox(&remote, &path).await })
            })
            .await?;
        // Kept as the same mailbox, so that its messages need not be downloaded again.
        self.context.db.mailbox_set_path(id, &renamed, path).await?;
        self.context.emit(Event::MailChanged(MailChange::Mailboxes));
        self.sync_now(Some(&mailbox.account_id));
        Ok(())
    }

    pub async fn delete_mailbox(&self, id: &MailboxId) -> Result<()> {
        let mailbox = self.context.db.stored_mailbox(id).await?;
        let remote = mailbox.remote_id.unwrap_or_default();
        self.foreground(&mailbox.account_id, CALL, |session| {
            let remote = remote.clone();
            Box::pin(async move { session.delete_mailbox(&remote).await })
        })
        .await?;
        self.sync_now(Some(&mailbox.account_id));
        Ok(())
    }

    async fn snooze_clock(self) {
        loop {
            match self.context.db.snooze_wake(now_ms()).await {
                Ok(woken) if !woken.is_empty() => {
                    self.context.emit(Event::MailChanged(MailChange::Added));
                    self.context.emit(Event::Reminder { messages: woken });
                }
                Ok(_) => {}
                Err(error) => tracing::error!(%error, "could not return snoozed messages"),
            }
            let next = self.context.db.next_snooze().await.ok().flatten();
            if self.rest_until(next, &self.snooze).await {
                return;
            }
        }
    }

    /// Tells the person about follow-ups when they are due, also those that became due while VELORA
    /// was not running.
    async fn follow_up_clock(self) {
        loop {
            match self.context.db.follow_ups_remind(now_ms()).await {
                Ok(due) if !due.is_empty() => {
                    self.context.emit(Event::FollowUpsChanged);
                    self.context.emit(Event::FollowUpsDue { follow_ups: due });
                }
                Ok(_) => {}
                Err(error) => tracing::error!(%error, "could not look for due follow-ups"),
            }
            let next = self.context.db.next_follow_up().await.ok().flatten();
            if self.rest_until(next, &self.context.follow_ups).await {
                return;
            }
        }
    }

    /// Waits for a moment, a change or a minute, whichever comes first. Returns whether VELORA is
    /// stopping.
    async fn rest_until(&self, next: Option<i64>, changed: &Notify) -> bool {
        // Short steps, because timers stand still while a computer sleeps.
        let wait = next.map_or(60_000, |at| (at - now_ms()).clamp(0, 60_000));
        let wait = Duration::from_millis(u64::try_from(wait).unwrap_or(0).max(50));
        tokio::select! {
            () = self.cancel.cancelled() => true,
            () = changed.notified() => false,
            () = tokio::time::sleep(wait) => false,
        }
    }
}

mod futures_task {
    use std::pin::Pin;
    pub type BoxedTask = Pin<Box<dyn Future<Output = ()> + Send>>;
}

/// Waits longer after each failure, with some randomness so that many clients do not return at
/// the same moment.
pub(crate) fn backoff(failures: u32) -> Duration {
    let base = 5_000_u64.saturating_mul(1 << failures.min(8)).min(15 * 60_000);
    Duration::from_millis(base + rand::random_range(0..=base / 4))
}

/// Reports a failed connection and waits until it is worth trying again.
pub(crate) async fn recover(
    context: &Context,
    account: &AccountId,
    signals: &Signals,
    error: SyncError,
    failures: u32,
) {
    let delay = backoff(failures);
    let error = match error {
        SyncError::Mail(error) => error,
        SyncError::Storage(error) => {
            tracing::error!(%account, %error, "the local store failed");
            MailError::Protocol(error.to_string())
        }
    };
    tracing::warn!(%account, %error, "synchronisation stopped");
    let message = error.to_string();
    let retry_at = now_ms() + i64::try_from(delay.as_millis()).unwrap_or(0);
    let (status, kind) = match error {
        MailError::Auth(_) => {
            (AccountStatus::NeedsAuth { message: message.clone() }, ActivityKind::SignInNeeded)
        }
        MailError::Network(_) => (
            AccountStatus::Offline { message: message.clone(), retry_at },
            ActivityKind::SyncFailed,
        ),
        _ => {
            (AccountStatus::Failed { message: message.clone(), retry_at }, ActivityKind::SyncFailed)
        }
    };
    {
        let mut health = lock(&context.health);
        let health = health.entry(account.clone()).or_default();
        health.last_error = Some((now_ms(), message.clone()));
        health.failures = failures + 1;
    }
    // Every further attempt would only repeat it.
    if failures == 0 {
        context.note(kind, account, &message).await;
    }
    let needs_person = matches!(status, AccountStatus::NeedsAuth { .. });
    context.set_status(account, status);
    recover_wait(signals, delay, needs_person).await;
}

/// Waits for the delay or a request to sync. New operations alone are no reason to hurry. A
/// rejected password is never tried again by itself, because that can lock an account.
async fn recover_wait(signals: &Signals, delay: Duration, needs_person: bool) {
    let until = tokio::time::Instant::now() + delay;
    loop {
        tokio::select! {
            () = tokio::time::sleep_until(until), if !needs_person => return,
            () = signals.sync.notified() => {
                if signals.full.load(Ordering::Relaxed) { return }
            }
        }
    }
}
