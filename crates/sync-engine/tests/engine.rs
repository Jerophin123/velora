#![allow(clippy::unwrap_used, clippy::panic)]

use std::{path::PathBuf, sync::Arc, time::Duration};

use tokio::sync::broadcast;
use velora_auth::{MemoryStore, OAuthClients, Vault};
use velora_domain::*;
use velora_mime_engine::{Content, Headers};
use velora_protocol_core::{Secret, Tls};
use velora_storage::{Database, FileStore, OperationKind};
use velora_sync_engine::{Engine, Event};
use velora_test_servers::{PASSWORD, TestServer, USER, mail};

struct Fixture {
    dir: tempfile::TempDir,
    server: TestServer,
    db: Database,
    files: FileStore,
    vault: Vault,
    tls: Tls,
    engine: Engine,
    events: broadcast::Receiver<Event>,
    account: AccountId,
}

fn config(server: &TestServer, protocol: Protocol) -> AccountConfig {
    let endpoint = |port| Endpoint::new("localhost", port, Security::Tls);
    AccountConfig {
        name: "Work".into(),
        email: USER.into(),
        provider: Provider::Custom,
        protocol,
        auth: AuthMethod::Password,
        username: USER.into(),
        incoming: endpoint(match protocol {
            Protocol::Imap => server.imap,
            Protocol::Jmap => server.jmap,
            Protocol::Pop3 => server.pop3,
        }),
        outgoing: (protocol != Protocol::Jmap).then(|| endpoint(server.smtp)),
        outgoing_sign_in: OutgoingSignIn::Same,
        outgoing_username: String::new(),
        sync_days: 10_000,
        delete_after_days: None,
    }
}

impl Fixture {
    async fn new(protocol: Protocol, before: impl FnOnce(&TestServer)) -> Self {
        let server = TestServer::start().await;
        before(&server);
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("velora.sqlite3")).await.unwrap();
        let files = FileStore::new(dir.path().join("files"));
        let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
        let vault =
            Vault::new(Arc::new(MemoryStore::default()), tls.clone(), OAuthClients::default());
        let account = AccountId::new();
        db.account_insert(&account, &config(&server, protocol), "Ann").await.unwrap();
        vault.account_set(&account, Secret::new(PASSWORD.to_owned())).await.unwrap();
        let engine = Engine::new(db.clone(), files.clone(), vault.clone(), tls.clone());
        let events = engine.subscribe();
        engine.start().await.unwrap();
        Self { dir, server, db, files, vault, tls, engine, events, account }
    }

    /// Waits for something to become true. Everything here is asynchronous.
    async fn until(&self, what: &str, check: impl AsyncFn(&Self) -> bool) {
        for _ in 0..400 {
            if check(self).await {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("never happened: {what}; statuses: {:?}", self.engine.statuses());
    }

    async fn idle(&self) {
        self.until("idle", async |f| {
            f.db.account(&f.account).await.unwrap().last_sync_at.is_some()
                && f.engine.statuses().get(&f.account) == Some(&AccountStatus::Idle)
        })
        .await;
    }

    async fn event(&mut self, wanted: impl Fn(&Event) -> bool) -> Event {
        let search = async {
            loop {
                match self.events.recv().await {
                    Ok(event) if wanted(&event) => return event,
                    Ok(_) | Err(broadcast::error::RecvError::Lagged(_)) => {}
                    Err(error) => panic!("{error}"),
                }
            }
        };
        tokio::time::timeout(Duration::from_secs(10), search).await.unwrap()
    }

    async fn list(&self, role: MailboxRole) -> Vec<MessageSummary> {
        let request = ListRequest {
            view: MailView::Unified { role },
            filter: ListFilter::All,
            query: String::new(),
            after: None,
            limit: 500,
        };
        self.db.messages_list(&request).await.unwrap().messages
    }

    async fn subjects(&self, role: MailboxRole) -> Vec<String> {
        let mut subjects: Vec<_> = self.list(role).await.into_iter().map(|m| m.subject).collect();
        subjects.sort();
        subjects
    }

    fn on_server(&self, folder: &str) -> Vec<(String, Vec<String>)> {
        let store = self.server.store();
        let folder = store.folders.iter().find(|f| f.name == folder).unwrap();
        folder
            .messages
            .iter()
            .map(|m| (velora_message_parser::parse_headers(&m.raw).subject, m.flags.clone()))
            .collect()
    }

    fn set_offline(&self, offline: bool) {
        self.server.store().offline = offline;
    }

    async fn queue(&self, subject: &str, to: &str) -> DraftId {
        let identity = self.db.identities().await.unwrap().remove(0);
        let draft = Draft {
            id: DraftId::new(),
            account_id: self.account.clone(),
            kind: ComposeKind::New,
            source_id: None,
            content: DraftContent {
                identity_id: identity.id.clone(),
                to: vec![Address::new("", to)],
                cc: vec![],
                bcc: vec![Address::new("", "hidden@localhost")],
                subject: subject.into(),
                html: String::new(),
                text: "Hello".into(),
                sign: false,
                encrypt: false,
                follow_up_at: None,
            },
            attachments: vec![],
            state: DraftState::Editing,
            error: None,
            send_at: None,
            updated_at: now_ms(),
        };
        self.db.draft_save(&draft).await.unwrap();
        let headers = Headers {
            from: identity.address(),
            to: draft.content.to.clone(),
            cc: vec![],
            subject: subject.into(),
            message_id: velora_mime_engine::new_message_id(USER),
            date_ms: now_ms(),
            in_reply_to: None,
            references: vec![],
        };
        let entity =
            velora_mime_engine::entity(Content { text: "Hello".into(), html: None, files: vec![] });
        let raw = velora_mime_engine::message(&headers, &entity);
        self.files.write(&self.files.outgoing(&draft.id), &raw).await.unwrap();
        self.db.draft_queue(&draft.id, Some(now_ms())).await.unwrap();
        self.engine.outbox_changed(&self.account);
        draft.id
    }

    fn sent(&self) -> usize {
        self.server.store().sent.len()
    }

    fn message_files(&self) -> usize {
        fn count(dir: PathBuf) -> usize {
            std::fs::read_dir(dir).map_or(0, |entries| {
                entries.flatten().map(|e| if e.path().is_dir() { count(e.path()) } else { 1 }).sum()
            })
        }
        count(self.dir.path().join("files"))
    }
}

fn three(server: &TestServer) {
    for subject in ["One", "Two", "Three"] {
        server.deliver("INBOX", &mail("Bo <bo@x.example>", subject, "the heron stood still"));
    }
    server.deliver("Archive", &mail("Bo <bo@x.example>", "Old", "archived"));
}

async fn reads_and_changes(protocol: Protocol) {
    let mut f = Fixture::new(protocol, three).await;
    f.idle().await;
    assert_eq!(f.subjects(MailboxRole::Inbox).await, ["One", "Three", "Two"]);
    assert_eq!(f.subjects(MailboxRole::Archive).await, ["Old"]);
    let message = f.list(MailboxRole::Inbox).await.remove(0);
    let detail = f.db.message(&message.id).await.unwrap();
    assert_eq!(detail.body, BodyState::Present);
    assert!(detail.text.contains("heron"));

    // Arrives without asking.
    f.server.deliver("INBOX", &mail("Cy <cy@x.example>", "Fresh", "just now"));
    let Event::NewMail { messages } = f.event(|e| matches!(e, Event::NewMail { .. })).await else {
        panic!()
    };
    assert_eq!(f.db.message(&messages[0]).await.unwrap().summary.subject, "Fresh");

    // Local changes reach the server.
    let inbox = f.list(MailboxRole::Inbox).await;
    let id = |subject: &str| inbox.iter().find(|m| m.subject == subject).unwrap().id.clone();
    f.db.flag_set(&[id("One")], &OperationKind::Starred { on: true }).await.unwrap();
    f.db.flag_set(&[id("One"), id("Two")], &OperationKind::Read { on: true }).await.unwrap();
    let archive =
        f.db.mailbox_with_role(&f.account, MailboxRole::Archive).await.unwrap().unwrap().id;
    f.db.messages_move(&[id("Two")], &archive, None).await.unwrap();
    let gone = f.db.messages_delete(&[id("Three")]).await.unwrap();
    drop(gone);
    f.engine.operations_added();
    f.until("server has the changes", async |f| {
        let inbox = f.on_server("INBOX");
        inbox.len() == 2 && inbox[0].1.len() == 2 && f.on_server("Archive").len() == 2
    })
    .await;
    f.until("journal is empty", async |f| f.db.operations_summary().await.unwrap().is_empty())
        .await;
    assert_eq!(f.subjects(MailboxRole::Archive).await, ["Old", "Two"]);

    // Changes made elsewhere arrive, and content goes with the message.
    let files = f.message_files();
    {
        let mut store = f.server.store();
        let next = store.modseq + 1;
        store.modseq = next;
        let inbox = store.folders.iter_mut().find(|f| f.name == "INBOX").unwrap();
        let fresh = inbox.messages.first_mut().unwrap();
        fresh.flags.clear();
        fresh.modseq = next;
    }
    f.server.notify();
    f.engine.sync_now(None);
    f.until("read state from elsewhere", async |f| {
        f.list(MailboxRole::Inbox).await.iter().all(|m| !m.read && !m.starred)
    })
    .await;
    assert_eq!(f.message_files(), files);

    tokio::time::timeout(Duration::from_secs(5), f.engine.shutdown()).await.unwrap();
}

#[tokio::test]
async fn imap_reads_and_changes_mail() {
    reads_and_changes(Protocol::Imap).await;
}

#[tokio::test]
async fn jmap_reads_and_changes_mail() {
    reads_and_changes(Protocol::Jmap).await;
}

#[tokio::test]
async fn changes_made_offline_are_carried_out_after_a_restart() {
    let f = Fixture::new(Protocol::Imap, three).await;
    f.idle().await;
    f.engine.shutdown().await;
    f.set_offline(true);

    let id = f.list(MailboxRole::Inbox).await.into_iter().find(|m| m.subject == "One").unwrap().id;
    f.db.flag_set(std::slice::from_ref(&id), &OperationKind::Read { on: true }).await.unwrap();
    let trash = f.db.mailbox_with_role(&f.account, MailboxRole::Trash).await.unwrap().unwrap().id;
    f.db.messages_move(&[id], &trash, None).await.unwrap();

    let engine = Engine::new(f.db.clone(), f.files.clone(), f.vault.clone(), f.tls.clone());
    engine.start().await.unwrap();
    f.until("offline", async |f| {
        matches!(engine.statuses().get(&f.account), Some(AccountStatus::Offline { .. }))
    })
    .await;
    assert_eq!(f.subjects(MailboxRole::Trash).await, ["One"]);

    f.set_offline(false);
    engine.sync_now(None);
    f.until("trashed on the server", async |f| {
        f.on_server("Trash")
            .iter()
            .any(|(subject, flags)| subject == "One" && flags.iter().any(|f| f == "\\Seen"))
    })
    .await;
    assert_eq!(f.on_server("INBOX").len(), 2);
    engine.shutdown().await;
}

#[tokio::test]
async fn a_move_whose_answer_was_lost_is_not_lost_itself() {
    let f = Fixture::new(Protocol::Imap, three).await;
    f.idle().await;
    f.server.break_at("after UID MOVE");
    let id = f.list(MailboxRole::Inbox).await.into_iter().find(|m| m.subject == "One").unwrap().id;
    let archive =
        f.db.mailbox_with_role(&f.account, MailboxRole::Archive).await.unwrap().unwrap().id;
    f.db.messages_move(&[id], &archive, None).await.unwrap();
    f.engine.operations_added();
    f.until("reconnected", async |f| {
        matches!(f.engine.statuses().get(&f.account), Some(AccountStatus::Offline { .. }))
    })
    .await;
    f.engine.sync_now(None);
    f.until("journal is empty", async |f| f.db.operations_summary().await.unwrap().is_empty())
        .await;
    f.idle().await;
    assert_eq!(f.subjects(MailboxRole::Archive).await, ["Old", "One"]);
    assert_eq!(f.subjects(MailboxRole::Inbox).await, ["Three", "Two"]);
    assert_eq!(f.on_server("Archive").len(), 2);
}

#[tokio::test]
async fn a_renumbered_mailbox_is_read_again_without_losing_or_repeating_mail() {
    let f = Fixture::new(Protocol::Imap, three).await;
    f.idle().await;
    {
        let mut store = f.server.store();
        let inbox = store.folders.iter_mut().find(|f| f.name == "INBOX").unwrap();
        inbox.validity += 1;
        for message in &mut inbox.messages {
            message.uid += 50;
        }
        inbox.next += 50;
    }
    let before: Vec<_> = f.list(MailboxRole::Inbox).await.into_iter().map(|m| m.id).collect();
    f.server.store().offline = false;
    f.server.break_at("IDLE");
    f.server.notify();
    f.engine.sync_now(None);
    let inbox = f.db.mailbox_with_role(&f.account, MailboxRole::Inbox).await.unwrap().unwrap().id;
    f.until("new numbers", async |f| {
        let known = f.db.known_uids(&inbox).await.unwrap();
        if known.len() == 3 && known.iter().all(|uid| uid.parse::<u32>().unwrap() > 50) {
            return true;
        }
        f.engine.sync_now(None);
        false
    })
    .await;
    let after: Vec<_> = f.list(MailboxRole::Inbox).await.into_iter().map(|m| m.id).collect();
    assert_eq!(after, before);
}

async fn sends(protocol: Protocol) {
    let mut f = Fixture::new(protocol, |_| {}).await;
    f.idle().await;
    f.queue("Quarterly", "bo@localhost").await;
    f.event(|e| matches!(e, Event::MessageSent { .. })).await;
    {
        let store = f.server.store();
        assert_eq!(store.sent[0].to, ["bo@localhost", "hidden@localhost"]);
        assert!(!store.sent[0].raw.contains("hidden@localhost"));
    }
    if protocol != Protocol::Pop3 {
        f.until("a copy on the server", async |f| f.on_server("Sent").len() == 1).await;
    }
    f.idle().await;
    f.engine.sync_now(None);
    f.until("exactly one copy here", async |f| {
        f.subjects(MailboxRole::Sent).await == ["Quarterly"]
    })
    .await;
    assert!(f.db.drafts().await.unwrap().is_empty());
    let copy = f.list(MailboxRole::Sent).await.remove(0);
    f.until("its content", async |f| {
        f.db.message(&copy.id).await.unwrap().body == BodyState::Present
    })
    .await;
    let suggested = f.db.addresses_suggest("bo@", 5).await.unwrap();
    assert_eq!(suggested[0].email, "bo@localhost");
}

#[tokio::test]
async fn imap_accounts_send_and_keep_a_copy() {
    sends(Protocol::Imap).await;
}

#[tokio::test]
async fn jmap_accounts_send_and_keep_a_copy() {
    sends(Protocol::Jmap).await;
}

#[tokio::test]
async fn pop3_accounts_send_and_keep_a_copy() {
    sends(Protocol::Pop3).await;
}

#[tokio::test]
async fn a_message_that_may_have_been_sent_is_never_repeated() {
    let mut f = Fixture::new(Protocol::Imap, |_| {}).await;
    f.idle().await;
    f.server.break_at("smtp after content");
    let id = f.queue("Once", "bo@localhost").await;
    f.event(|e| matches!(e, Event::SendFailed { .. })).await;
    assert_eq!(f.db.draft(&id).await.unwrap().state, DraftState::Uncertain);
    f.engine.sync_now(None);
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(f.sent(), 1);
}

#[tokio::test]
async fn temporary_trouble_is_retried_and_refusals_are_reported() {
    let mut f = Fixture::new(Protocol::Imap, |_| {}).await;
    f.idle().await;
    f.server.break_at("smtp DATA");
    let id = f.queue("Later", "bo@localhost").await;
    f.until("queued again", async |f| {
        let draft = f.db.draft(&id).await.unwrap();
        draft.state == DraftState::Queued && draft.error.is_some()
    })
    .await;
    assert_eq!(f.sent(), 0);
    f.db.draft_queue(&id, Some(now_ms())).await.unwrap();
    f.engine.outbox_changed(&f.account);
    f.event(|e| matches!(e, Event::MessageSent { .. })).await;
    assert_eq!(f.sent(), 1);

    f.server.store().rejected.push("nobody@localhost".into());
    let id = f.queue("Refused", "nobody@localhost").await;
    f.event(|e| matches!(e, Event::SendFailed { .. })).await;
    assert_eq!(f.db.draft(&id).await.unwrap().state, DraftState::Failed);
}

#[tokio::test]
async fn a_changed_password_asks_the_person_and_does_not_hammer_the_server() {
    let f = Fixture::new(Protocol::Imap, |server| server.store().password = "changed".into()).await;
    f.until("needs sign-in", async |f| {
        matches!(f.engine.statuses().get(&f.account), Some(AccountStatus::NeedsAuth { .. }))
    })
    .await;
    f.vault.account_set(&f.account, Secret::new("changed".to_owned())).await.unwrap();
    f.engine.sync_now(Some(&f.account));
    f.idle().await;
}

#[tokio::test]
async fn rules_run_before_anyone_is_told() {
    let mut f = Fixture::new(Protocol::Imap, |_| {}).await;
    f.idle().await;
    let label = f.db.label_create("Newsletters").await.unwrap();
    let rule = Rule {
        id: RuleId::new(),
        name: "Newsletters".into(),
        enabled: true,
        account_id: None,
        match_all: true,
        conditions: vec![RuleCondition {
            field: RuleField::Body,
            test: RuleTest::Contains,
            value: "unsubscribe".into(),
        }],
        actions: vec![RuleAction::Label { label_id: label.id.clone() }, RuleAction::Archive],
        stop: false,
    };
    f.db.rule_save(&rule).await.unwrap();
    f.server.deliver("INBOX", &mail("News <n@x.example>", "Weekly", "Click to unsubscribe"));
    f.server.deliver("INBOX", &mail("Bo <bo@x.example>", "Lunch", "Tomorrow?"));
    let Event::NewMail { messages } = f.event(|e| matches!(e, Event::NewMail { .. })).await else {
        panic!()
    };
    for id in messages {
        assert_eq!(f.db.message(&id).await.unwrap().summary.subject, "Lunch");
    }
    f.until("archived on the server", async |f| {
        f.on_server("Archive")
            .first()
            .is_some_and(|(_, flags)| flags.iter().any(|f| f == "newsletters"))
    })
    .await;
    assert_eq!(f.subjects(MailboxRole::Inbox).await, ["Lunch"]);
}

#[tokio::test]
async fn pop3_downloads_once_and_cleans_up_when_asked() {
    let f = Fixture::new(Protocol::Pop3, |server| {
        for subject in ["One", "Two"] {
            server.deliver("INBOX", &mail("Bo <bo@x.example>", subject, "text"));
        }
    })
    .await;
    f.idle().await;
    assert_eq!(f.subjects(MailboxRole::Inbox).await, ["One", "Two"]);
    assert_eq!(f.on_server("INBOX").len(), 2);

    // Deleted here, it must not come back while the server still has it.
    let id = f.list(MailboxRole::Inbox).await.remove(0).id;
    f.db.messages_delete(&[id]).await.unwrap();
    f.server.deliver("INBOX", &mail("Bo <bo@x.example>", "Three", "text"));
    f.engine.sync_now(None);
    f.until("the new one", async |f| {
        f.subjects(MailboxRole::Inbox).await.contains(&"Three".to_owned())
    })
    .await;
    f.idle().await;
    assert_eq!(f.list(MailboxRole::Inbox).await.len(), 2);

    let mut config = config(&f.server, Protocol::Pop3);
    config.delete_after_days = Some(0);
    f.db.account_update(&f.account, &config).await.unwrap();
    f.engine.start_account(f.db.account(&f.account).await.unwrap());
    f.until("server is empty", async |f| f.on_server("INBOX").is_empty()).await;
    assert_eq!(f.list(MailboxRole::Inbox).await.len(), 2);
}

#[tokio::test]
async fn snoozed_messages_return_by_themselves() {
    let mut f = Fixture::new(Protocol::Imap, three).await;
    f.idle().await;
    let id = f.list(MailboxRole::Inbox).await.remove(0).id;
    f.db.snooze(std::slice::from_ref(&id), Some(now_ms() + 400)).await.unwrap();
    f.engine.snooze_changed();
    assert_eq!(f.list(MailboxRole::Inbox).await.len(), 2);
    let event = f.event(|e| matches!(e, Event::Reminder { .. })).await;
    assert_eq!(event, Event::Reminder { messages: vec![id] });
    assert_eq!(f.list(MailboxRole::Inbox).await.len(), 3);
}

#[tokio::test]
async fn mailboxes_are_created_renamed_and_deleted() {
    let f = Fixture::new(Protocol::Imap, three).await;
    f.idle().await;
    let find = async |path: &str| {
        f.db.stored_mailboxes(&f.account).await.unwrap().into_iter().find(|m| m.path == path)
    };
    f.engine.create_mailbox(&f.account, "Déjà vu").await.unwrap();
    f.until("created", async |_| find("Déjà vu").await.is_some()).await;
    let id = find("Déjà vu").await.unwrap().id;
    f.engine.rename_mailbox(&id, "Later").await.unwrap();
    f.idle().await;
    assert_eq!(find("Later").await.unwrap().id, id);
    f.engine.delete_mailbox(&id).await.unwrap();
    f.until("deleted", async |_| find("Later").await.is_none()).await;
}

#[tokio::test]
async fn checking_a_connection_names_the_server_that_failed() {
    let server = TestServer::start().await;
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    for protocol in [Protocol::Imap, Protocol::Jmap, Protocol::Pop3] {
        let mut config = config(&server, protocol);
        let credentials = Vault::unsaved(&config, Secret::new(PASSWORD.to_owned()));
        velora_sync_engine::check(&tls, &config, &credentials, Some(&credentials)).await.unwrap();
        if let Some(outgoing) = &mut config.outgoing {
            outgoing.port = 1;
            let error = velora_sync_engine::check(&tls, &config, &credentials, Some(&credentials))
                .await
                .unwrap_err();
            assert!(!error.1, "the outgoing server is to blame");
        }
        // Without trusting the test authority the certificate must be refused.
        let error = velora_sync_engine::check(
            &Tls::new().unwrap(),
            &config,
            &credentials,
            Some(&credentials),
        )
        .await
        .unwrap_err();
        assert!(matches!(error.2, velora_protocol_core::MailError::Certificate(_)), "{error:?}");
    }
}

#[tokio::test]
async fn new_mail_is_sorted_before_rules_and_notifications() {
    let mut f = Fixture::new(Protocol::Imap, |_| {}).await;
    f.idle().await;
    let rule = |name: &str, category: Category, actions, stop| Rule {
        id: RuleId::new(),
        name: name.into(),
        enabled: true,
        account_id: None,
        match_all: true,
        conditions: vec![RuleCondition {
            field: RuleField::Category,
            test: RuleTest::Is,
            value: category.as_str().into(),
        }],
        actions,
        stop,
    };
    let quiet = rule("Quiet", Category::Newsletters, vec![RuleAction::Silence], true);
    let late = rule("Late", Category::Newsletters, vec![RuleAction::Star], false);
    let answer = rule(
        "Answer",
        Category::People,
        vec![RuleAction::FollowUp { days: 1 }, RuleAction::SetPriority { on: true }],
        false,
    );
    for rule in [&quiet, &late, &answer] {
        f.db.rule_save(rule).await.unwrap();
    }
    let paper = mail("Paper <p@x.example>", "Issue 7", "News").replacen(
        "Subject:",
        "List-Unsubscribe: <https://x.example/off>\r\nSubject:",
        1,
    );
    f.server.deliver("INBOX", &paper);
    f.server.deliver("INBOX", &mail("Bo <bo@x.example>", "Lunch", "Tomorrow?"));
    let Event::NewMail { messages } = f.event(|e| matches!(e, Event::NewMail { .. })).await else {
        panic!()
    };
    let told = f.db.message_summaries(&messages).await.unwrap();
    assert_eq!(told.len(), 1, "the newsletter arrives in silence");
    assert_eq!((told[0].category, told[0].priority), (Some(Category::People), true));
    assert!(told[0].follow_up_at.is_some());
    // The first rule ended the matter, so the second never saw the newsletter.
    f.until("both ran", async |f| f.db.rule_runs(None, 10).await.unwrap().len() == 2).await;
    assert!(f.db.rule_runs(Some(&late.id), 10).await.unwrap().is_empty());
    assert!(f.engine.health(&f.account).pushes, "the server offers IDLE");
}

#[tokio::test]
async fn headers_that_an_older_version_never_read_are_read_later() {
    for protocol in [Protocol::Imap, Protocol::Jmap] {
        let f = Fixture::new(protocol, |server| {
            let raw = mail("Dana <dana@paper.example>", "Issue 7", "News").replacen(
                "Subject:",
                "List-Unsubscribe: <https://paper.example/off>\r\nSubject:",
                1,
            );
            server.deliver("INBOX", &raw);
        })
        .await;
        f.idle().await;
        let kind = async |f: &Fixture| f.list(MailboxRole::Inbox).await[0].category;
        f.until("sorted", async |f| kind(f).await == Some(Category::Newsletters)).await;

        // As older versions left it: sorted without headers, and too large to be downloaded.
        let url = format!("sqlite://{}", f.dir.path().join("velora.sqlite3").display());
        let raw = sqlx::SqlitePool::connect(&url).await.unwrap();
        sqlx::query(
            "UPDATE messages SET list_info = NULL, unsubscribes = 0, category = 'people', sorted = 1,
                body = 'missing', size = 30000000",
        )
        .execute(&raw)
        .await
        .unwrap();
        assert_eq!(kind(&f).await, Some(Category::People));
        f.engine.sync_now(None);
        f.until("sorted again", async |f| kind(f).await == Some(Category::Newsletters)).await;
        assert!(f.db.headers_missing(&f.account, 10).await.unwrap().is_empty());
    }
}

#[tokio::test]
async fn spam_is_recognised_and_does_not_ring() {
    let mut f = Fixture::new(Protocol::Imap, |_| {}).await;
    f.idle().await;
    let flagged = mail("Eve <eve@x.example>", "Hello", "Buy").replacen(
        "Subject:",
        "X-Spam-Flag: YES\r\nSubject:",
        1,
    );
    f.server.deliver("INBOX", &flagged);
    f.server.deliver("Junk", &mail("Bo <bo@x.example>", "Old news", "Hi"));
    f.until("sorted", async |f| {
        f.list(MailboxRole::Inbox).await.first().and_then(|m| m.category) == Some(Category::Spam)
    })
    .await;
    f.server.deliver("INBOX", &mail("Cy <cy@x.example>", "Lunch", "Tomorrow?"));
    let Event::NewMail { messages } = f.event(|e| matches!(e, Event::NewMail { .. })).await else {
        panic!()
    };
    let told = f.db.message_summaries(&messages).await.unwrap();
    assert_eq!(told.iter().map(|m| m.subject.as_str()).collect::<Vec<_>>(), ["Lunch"]);
    f.engine.sync_now(None);
    f.until("what the server put there is spam too", async |f| {
        f.list(MailboxRole::Junk).await.first().and_then(|m| m.category) == Some(Category::Spam)
    })
    .await;
}

#[tokio::test]
async fn a_follow_up_on_a_sent_message_reminds_and_ends_with_the_answer() {
    let mut f = Fixture::new(Protocol::Imap, |_| {}).await;
    f.idle().await;
    let id = f.queue("Lamp?", "bo@x.example").await;
    f.event(|e| matches!(e, Event::MessageSent { .. })).await;
    f.until("sent", async |f| f.list(MailboxRole::Sent).await.len() == 1).await;
    assert!(f.db.draft(&id).await.is_err());
    let sent = f.list(MailboxRole::Sent).await.remove(0);
    assert_eq!(sent.category, None, "the person's own mail is not sorted");
    f.db.follow_up_set(&sent.id, FollowUpKind::Reply, now_ms() + 300, "").await.unwrap();
    f.engine.follow_ups_changed();
    f.event(|e| matches!(e, Event::FollowUpsDue { .. })).await;

    let message_id = f.db.message_facts(&sent.id).await.unwrap().message_id.unwrap();
    let answer = mail("Bo <bo@x.example>", "Re: Lamp?", "Brass").replacen(
        "Subject:",
        &format!("In-Reply-To: <{message_id}>\r\nSubject:"),
        1,
    );
    f.server.store().epoch = u64::try_from(now_ms() / 1000).unwrap() + 60;
    f.server.deliver("INBOX", &answer);
    f.until("answered", async |f| {
        f.db.follow_ups_resolved(10).await.unwrap().first().map(|f| f.state)
            == Some(FollowUpState::Answered)
    })
    .await;
}

#[tokio::test]
async fn outages_are_remembered_and_never_look_up_to_date() {
    let f = Fixture::new(Protocol::Imap, |server| server.store().offline = true).await;
    f.until("offline", async |f| {
        matches!(
            f.engine.statuses().get(&f.account),
            Some(AccountStatus::Offline { .. } | AccountStatus::Failed { .. })
        )
    })
    .await;
    assert!(f.engine.health(&f.account).last_error.is_some());
    f.set_offline(false);
    f.engine.sync_now(None);
    f.idle().await;
    f.until("recorded", async |f| {
        let kinds: Vec<_> =
            f.db.activity(&f.account, 10).await.unwrap().into_iter().map(|a| a.kind).collect();
        kinds.contains(&ActivityKind::SyncFailed) && kinds.contains(&ActivityKind::SyncRecovered)
    })
    .await;
    assert_eq!(f.engine.health(&f.account).failures, 0);
}
