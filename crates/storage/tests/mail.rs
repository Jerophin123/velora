#![allow(clippy::unwrap_used)]

use velora_domain::*;
use velora_storage::{Database, OperationKind, Sorted, StorageError};

struct Fixture {
    _dir: tempfile::TempDir,
    db: Database,
    account: AccountId,
}

impl Fixture {
    async fn new(protocol: Protocol) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("velora.sqlite3")).await.unwrap();
        let endpoint = Endpoint { host: "mail.example".into(), port: 993, security: Security::Tls };
        let config = AccountConfig {
            name: "Work".into(),
            email: "me@example.com".into(),
            provider: Provider::Custom,
            protocol,
            auth: AuthMethod::Password,
            username: "me".into(),
            incoming: endpoint.clone(),
            outgoing: Some(endpoint),
            outgoing_sign_in: OutgoingSignIn::Same,
            outgoing_username: String::new(),
            sync_days: 30,
            delete_after_days: None,
        };
        let account = AccountId::new();
        db.account_insert(&account, &config, "Me").await.unwrap();
        assert_eq!(db.account(&account).await.unwrap().config, config);
        if protocol != Protocol::Pop3 {
            let remote =
                |id: &str, role| RemoteMailbox { remote_id: id.into(), path: id.into(), role };
            let boxes = [
                remote("INBOX", Some(MailboxRole::Inbox)),
                remote("Archive", Some(MailboxRole::Archive)),
                remote("Trash", Some(MailboxRole::Trash)),
                remote("Projects/Lamp", None),
            ];
            db.mailboxes_replace(&account, &boxes).await.unwrap();
        }
        Self { _dir: dir, db, account }
    }

    async fn mailbox(&self, path: &str) -> MailboxId {
        let all = self.db.stored_mailboxes(&self.account).await.unwrap();
        all.into_iter().find(|m| m.path == path).unwrap().id
    }

    async fn add(&self, mailbox: &MailboxId, message: Envelope) -> MessageId {
        self.db.messages_insert(&self.account, mailbox, &[message], true).await.unwrap().remove(0)
    }

    async fn list(&self, view: MailView, query: &str) -> Vec<String> {
        let request = ListRequest {
            view,
            filter: ListFilter::All,
            query: query.into(),
            after: None,
            limit: 50,
        };
        let page = self.db.messages_list(&request).await.unwrap();
        page.messages.into_iter().map(|m| m.subject).collect()
    }

    async fn in_mailbox(&self, id: &MailboxId) -> Vec<String> {
        self.list(MailView::Mailbox { mailbox_id: id.clone() }, "").await
    }

    async fn ready(&self) -> Vec<velora_storage::Operation> {
        self.db.operations_ready(&self.account, 100).await.unwrap()
    }
}

fn message(uid: &str, subject: &str, at: i64) -> Envelope {
    Envelope {
        remote_uid: uid.into(),
        message_id: Some(format!("{subject}@example.com")),
        subject: subject.into(),
        from: Address::new("Ann Lee", "ann@example.com"),
        to: vec![Address::new("Me", "me@example.com")],
        received_at: at,
        size: 100,
        ..Envelope::default()
    }
}

#[tokio::test]
async fn conversations_join_even_when_replies_arrive_first() {
    let f = Fixture::new(Protocol::Imap).await;
    let inbox = f.mailbox("INBOX").await;
    let reply = |uid, subject, at, refs: &[&str]| Envelope {
        references: refs.iter().map(|r| format!("{r}@example.com")).collect(),
        ..message(uid, subject, at)
    };
    f.add(&inbox, reply("3", "c", 30, &["b"])).await;
    f.add(&inbox, reply("2", "b", 20, &["a"])).await;
    let first = f.add(&inbox, message("1", "a", 10)).await;
    f.add(&inbox, message("4", "other", 40)).await;

    assert_eq!(f.in_mailbox(&inbox).await, ["other", "c"]);
    let conversation = f.db.conversation(&first).await.unwrap();
    assert_eq!(
        conversation.iter().map(|m| m.subject.as_str()).collect::<Vec<_>>(),
        ["a", "b", "c"]
    );
    assert_eq!(conversation[0].thread_count, 3);
}

#[tokio::test]
async fn pages_continue_without_gaps_or_repeats() {
    let f = Fixture::new(Protocol::Imap).await;
    let inbox = f.mailbox("INBOX").await;
    for n in 0..25 {
        // Several messages share a timestamp.
        f.add(&inbox, message(&n.to_string(), &format!("m{n}"), n / 4)).await;
    }
    let mut request = ListRequest {
        view: MailView::Unified { role: MailboxRole::Inbox },
        filter: ListFilter::All,
        query: String::new(),
        after: None,
        limit: 10,
    };
    let mut seen = std::collections::HashSet::new();
    let mut pages = 0;
    loop {
        let page = f.db.messages_list(&request).await.unwrap();
        pages += 1;
        for message in page.messages {
            assert!(seen.insert(message.id));
        }
        match page.next {
            Some(next) => request.after = Some(next),
            None => break,
        }
    }
    assert_eq!((seen.len(), pages), (25, 3));
}

#[tokio::test]
async fn searches_text_and_filters() {
    let f = Fixture::new(Protocol::Imap).await;
    let (inbox, trash) = (f.mailbox("INBOX").await, f.mailbox("Trash").await);
    let lamp = f.add(&inbox, message("1", "Lamp order", 1_772_323_200_000)).await;
    f.add(&trash, message("9", "Lamp in trash", 5)).await;
    f.add(&inbox, message("2", "Lunch", 5)).await;
    let body = ParsedBody { text: "The café delivers brass".into(), ..ParsedBody::default() };
    f.db.body_save(&lamp, &body).await.unwrap();
    // Saving again must replace the index entry.
    f.db.body_save(&lamp, &body).await.unwrap();

    let everything = || MailView::Everything { account_id: None };
    for query in [
        "cafe",
        "bra",
        "lamp from:ann",
        "to:me after:2026-03-01",
        "in:inbox lamp",
        "account:work brass",
    ] {
        assert_eq!(f.list(everything(), query).await, ["Lamp order"], "{query}");
    }
    assert!(f.list(everything(), "from:lamp").await.is_empty());
    assert!(f.list(everything(), "lamp is:read").await.is_empty());
    assert!(f.list(everything(), "lamp \" OR * NEAR(").await.is_empty());

    f.db.messages_delete(&[lamp]).await.unwrap();
    assert!(f.list(everything(), "brass").await.is_empty());
}

#[tokio::test]
async fn a_flag_and_its_undo_cancel_out_and_survive_sync() {
    let f = Fixture::new(Protocol::Imap).await;
    let inbox = f.mailbox("INBOX").await;
    let id = f.add(&inbox, message("1", "a", 1)).await;
    let read = |on| OperationKind::Read { on };

    f.db.flag_set(std::slice::from_ref(&id), &read(true)).await.unwrap();
    assert_eq!(f.ready().await.len(), 1);
    // The server still reports the old state; the local change wins.
    let stale = [("1".to_owned(), Flags::default())];
    assert_eq!(f.db.flags_apply(&inbox, &stale).await.unwrap(), 0);
    f.db.flag_set(std::slice::from_ref(&id), &read(false)).await.unwrap();
    assert!(f.ready().await.is_empty());

    // Once an operation is running, its opposite has to follow it.
    f.db.flag_set(std::slice::from_ref(&id), &read(true)).await.unwrap();
    f.db.operations_start(&[f.ready().await[0].id]).await.unwrap();
    f.db.flag_set(std::slice::from_ref(&id), &read(false)).await.unwrap();
    assert_eq!(f.ready().await.len(), 2);

    for operation in f.ready().await {
        f.db.operation_done(&f.account, &operation, None).await.unwrap();
    }
    let server = [("1".to_owned(), Flags { starred: true, ..Flags::default() })];
    assert_eq!(f.db.flags_apply(&inbox, &server).await.unwrap(), 1);
    assert!(f.db.message(&id).await.unwrap().summary.starred);
}

#[tokio::test]
async fn moves_can_be_undone_redirected_and_adopted() {
    let f = Fixture::new(Protocol::Imap).await;
    let (inbox, archive, trash) =
        (f.mailbox("INBOX").await, f.mailbox("Archive").await, f.mailbox("Trash").await);
    let id = [f.add(&inbox, message("7", "a", 1)).await];

    f.db.flag_set(&id, &OperationKind::Starred { on: true }).await.unwrap();
    f.db.messages_move(&id, &archive, None).await.unwrap();
    assert!(f.in_mailbox(&inbox).await.is_empty());
    assert_eq!(f.in_mailbox(&archive).await, ["a"]);
    // The flag goes first, to where the server still has the message.
    let ready = f.ready().await;
    assert_eq!(ready.len(), 2);
    assert!(ready.iter().all(|op| op.mailbox_id == inbox && op.remote_uid == "7"));
    // Sync must not bring it back to the inbox meanwhile.
    assert!(f.db.known_uids(&inbox).await.unwrap().contains("7"));

    f.db.messages_move(&id, &trash, None).await.unwrap();
    assert_eq!(f.ready().await[1].target_id.as_ref(), Some(&trash));
    f.db.messages_move(&id, &inbox, None).await.unwrap();
    assert_eq!(f.ready().await.len(), 1, "moving back cancels the move");
    assert_eq!(f.in_mailbox(&inbox).await, ["a"]);

    // The server does not report the new identifier, so the next sync recognises the message.
    f.db.messages_move(&id, &archive, None).await.unwrap();
    for operation in f.ready().await {
        f.db.operation_done(&f.account, &operation, None).await.unwrap();
    }
    let found =
        f.db.messages_insert(&f.account, &archive, &[message("70", "a", 1)], true).await.unwrap();
    assert!(found.is_empty());
    assert_eq!(f.db.message_location(&id[0]).await.unwrap().unwrap().2, "70");
}

#[tokio::test]
async fn a_second_move_waits_for_the_identifier_of_the_first() {
    let f = Fixture::new(Protocol::Imap).await;
    let (inbox, archive, trash) =
        (f.mailbox("INBOX").await, f.mailbox("Archive").await, f.mailbox("Trash").await);
    let id = [f.add(&inbox, message("7", "a", 1)).await];
    f.db.messages_move(&id, &archive, None).await.unwrap();
    let first = f.ready().await.remove(0);
    f.db.operations_start(&[first.id]).await.unwrap();
    f.db.messages_move(&id, &trash, None).await.unwrap();
    assert_eq!(f.ready().await.len(), 1);
    f.db.operation_done(&f.account, &first, Some("71")).await.unwrap();
    let second = f.ready().await.remove(0);
    assert_eq!((second.mailbox_id, second.remote_uid.as_str()), (archive, "71"));
}

#[tokio::test]
async fn refused_moves_return_the_message() {
    let f = Fixture::new(Protocol::Imap).await;
    let (inbox, archive) = (f.mailbox("INBOX").await, f.mailbox("Archive").await);
    let id = [f.add(&inbox, message("7", "a", 1)).await];
    f.db.messages_move(&id, &archive, None).await.unwrap();
    f.db.operation_refused(&f.ready().await[0], "no permission").await.unwrap();
    assert_eq!(f.in_mailbox(&inbox).await, ["a"]);
    assert!(f.ready().await.is_empty());
    assert_eq!(f.db.operations_summary().await.unwrap()[0].error.as_deref(), Some("no permission"));
}

#[tokio::test]
async fn deleting_before_a_move_is_confirmed_still_reaches_the_server() {
    let f = Fixture::new(Protocol::Imap).await;
    let (inbox, trash) = (f.mailbox("INBOX").await, f.mailbox("Trash").await);
    let id = [f.add(&inbox, message("7", "a", 1)).await];
    f.db.messages_move(&id, &trash, None).await.unwrap();
    let first = f.ready().await.remove(0);
    f.db.operations_start(&[first.id]).await.unwrap();
    assert!(f.db.messages_delete(&id).await.unwrap().is_empty());
    assert!(f.in_mailbox(&trash).await.is_empty());
    assert!(f.db.operation_done(&f.account, &first, None).await.unwrap().is_empty());
    assert!(f.ready().await.is_empty());
    // Sync finds it in the trash and hands its identifier to the waiting deletion.
    f.db.messages_insert(&f.account, &trash, &[message("8", "a", 1)], true).await.unwrap();
    assert!(f.in_mailbox(&trash).await.is_empty());
    let deletion = f.ready().await.remove(0);
    assert_eq!((deletion.kind.clone(), deletion.remote_uid.as_str()), (OperationKind::Delete, "8"));
    assert_eq!(f.db.operation_done(&f.account, &deletion, None).await.unwrap(), id);
}

#[tokio::test]
async fn renumbered_mailboxes_keep_messages_and_drop_missing_ones() {
    let f = Fixture::new(Protocol::Imap).await;
    let inbox = f.mailbox("INBOX").await;
    let kept = f.add(&inbox, message("1", "kept", 1)).await;
    let lost = f.add(&inbox, message("2", "lost", 2)).await;
    f.db.mailbox_forget_uids(&inbox).await.unwrap();
    f.db.messages_insert(&f.account, &inbox, &[message("101", "kept", 1)], true).await.unwrap();
    assert_eq!(f.db.locations_settle(&f.account, &inbox).await.unwrap(), [lost]);
    assert_eq!(f.db.message_location(&kept).await.unwrap().unwrap().2, "101");
}

#[tokio::test]
async fn provider_ids_give_one_message_in_several_mailboxes() {
    let f = Fixture::new(Protocol::Imap).await;
    let (inbox, archive) = (f.mailbox("INBOX").await, f.mailbox("Archive").await);
    let gmail = |uid: &str| Envelope { provider_id: Some("g1".into()), ..message(uid, "a", 1) };
    let id = f.add(&inbox, gmail("1")).await;
    let again = f.db.messages_insert(&f.account, &archive, &[gmail("5")], true).await.unwrap();
    assert!(again.is_empty());
    assert_eq!(f.db.message(&id).await.unwrap().summary.mailbox_ids.len(), 2);
    assert!(f.db.locations_remove(&f.account, &inbox, &["1".into()]).await.unwrap().is_empty());
    assert_eq!(f.db.locations_remove(&f.account, &archive, &["5".into()]).await.unwrap(), [id]);
}

#[tokio::test]
async fn sent_copies_are_uploaded_once() {
    let f = Fixture::new(Protocol::Imap).await;
    let sent = f.mailbox("Archive").await;
    let id =
        f.db.local_copy_insert(&f.account, &sent, &message("local", "a", 1), true).await.unwrap();
    let upload = f.ready().await.remove(0);
    assert_eq!((upload.kind.clone(), &upload.mailbox_id), (OperationKind::Append, &sent));
    assert!(f.db.locations_settle(&f.account, &sent).await.unwrap().is_empty());
    f.db.operation_done(&f.account, &upload, Some("12")).await.unwrap();
    assert_eq!(f.db.message_location(&id.unwrap()).await.unwrap().unwrap().2, "12");
}

#[tokio::test]
async fn snoozed_messages_leave_the_inbox_and_return_on_top() {
    let f = Fixture::new(Protocol::Imap).await;
    let inbox = f.mailbox("INBOX").await;
    let id = f.add(&inbox, message("1", "snoozed", 1)).await;
    f.add(&inbox, message("2", "newer", 50)).await;
    f.db.snooze(std::slice::from_ref(&id), Some(100)).await.unwrap();
    assert_eq!(f.in_mailbox(&inbox).await, ["newer"]);
    assert_eq!(f.list(MailView::Snoozed, "").await, ["snoozed"]);
    assert_eq!(f.db.next_snooze().await.unwrap(), Some(100));
    assert!(f.db.snooze_wake(99).await.unwrap().is_empty());
    assert_eq!(f.db.snooze_wake(100).await.unwrap(), [id]);
    assert_eq!(f.in_mailbox(&inbox).await, ["snoozed", "newer"]);
}

#[tokio::test]
async fn pop3_changes_stay_local_and_deleted_messages_stay_gone() {
    let f = Fixture::new(Protocol::Pop3).await;
    let (inbox, trash) = (f.mailbox("Inbox").await, f.mailbox("Trash").await);
    let id = [f.add(&inbox, message("u1", "a", 1)).await];
    f.db.pop3_mark_seen(&f.account, &["u1".into()], 5).await.unwrap();
    f.db.flag_set(&id, &OperationKind::Read { on: true }).await.unwrap();
    f.db.messages_move(&id, &trash, None).await.unwrap();
    assert_eq!(f.db.messages_delete(&id).await.unwrap(), id);
    assert!(f.ready().await.is_empty());
    assert_eq!(f.db.pop3_seen(&f.account).await.unwrap().get("u1"), Some(&5));
}

#[tokio::test]
async fn the_outbox_never_resends_after_a_crash() {
    let f = Fixture::new(Protocol::Imap).await;
    let draft = Draft {
        id: DraftId::new(),
        account_id: f.account.clone(),
        kind: ComposeKind::New,
        source_id: None,
        content: DraftContent {
            identity_id: f.db.identities().await.unwrap()[0].id.clone(),
            to: vec![Address::new("", "a@b.example")],
            cc: vec![],
            bcc: vec![],
            subject: "Hi".into(),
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
        updated_at: 0,
    };
    f.db.draft_save(&draft).await.unwrap();
    assert!(f.db.outbox_claim(&f.account, 10).await.unwrap().is_none());
    f.db.draft_queue(&draft.id, Some(5)).await.unwrap();
    assert!(matches!(f.db.draft_save(&draft).await, Err(StorageError::Busy)));
    assert_eq!(f.db.outbox_claim(&f.account, 10).await.unwrap(), Some((draft.id.clone(), 1)));
    assert!(f.db.outbox_claim(&f.account, 10).await.unwrap().is_none());
    assert!(matches!(f.db.draft_delete(&draft.id).await, Err(StorageError::Busy)));

    assert_eq!(f.db.outbox_recover().await.unwrap(), 1);
    assert_eq!(f.db.draft(&draft.id).await.unwrap().state, DraftState::Uncertain);
    assert!(f.db.outbox_claim(&f.account, i64::MAX).await.unwrap().is_none());
}

#[tokio::test]
async fn labels_follow_server_keywords() {
    let f = Fixture::new(Protocol::Imap).await;
    let inbox = f.mailbox("INBOX").await;
    let label = f.db.label_create("Follow up").await.unwrap();
    assert!(matches!(f.db.label_create("follow UP").await, Err(StorageError::Duplicate)));
    let id = [f.add(&inbox, message("1", "a", 1)).await];
    f.db.label_set(&id, &label.id, true).await.unwrap();
    let view = || MailView::Label { label_id: label.id.clone() };
    assert_eq!(f.list(view(), "").await, ["a"]);
    let op = f.ready().await.remove(0);
    assert_eq!(op.kind, OperationKind::Keyword { name: label.keyword.clone(), on: true });
    f.db.operation_done(&f.account, &op, None).await.unwrap();
    f.db.flags_apply(&inbox, &[("1".into(), Flags::default())]).await.unwrap();
    assert_eq!(f.list(view(), "").await, ["a"], "a server without keywords changes nothing");
    let none = Flags { keywords: Some(vec![]), ..Flags::default() };
    f.db.flags_apply(&inbox, &[("1".into(), none)]).await.unwrap();
    assert!(f.list(view(), "").await.is_empty());
}

#[tokio::test]
async fn contacts_come_before_other_suggestions() {
    let f = Fixture::new(Protocol::Imap).await;
    let contact = Contact {
        id: ContactId::new(),
        name: "Anna".into(),
        emails: vec!["anna@x.example".into(), "a@y.example".into()],
        notes: String::new(),
    };
    f.db.contact_save(&contact).await.unwrap();
    f.db.correspondents_add(&[Address::new("Ann B", "ann@b.example")]).await.unwrap();
    f.db.correspondents_add(&[Address::new("", "ANN@b.example")]).await.unwrap();
    let found = f.db.addresses_suggest("ann", 5).await.unwrap();
    let emails: Vec<_> = found.iter().map(|a| a.email.as_str()).collect();
    assert_eq!(emails, ["a@y.example", "anna@x.example", "ann@b.example"]);
    assert_eq!(found[2].name, "Ann B");
    assert_eq!(f.db.contacts("y.ex").await.unwrap(), std::slice::from_ref(&contact));
    f.db.contact_delete(&contact.id).await.unwrap();
    assert!(f.db.contacts("").await.unwrap().is_empty());
}

#[tokio::test]
async fn removing_an_account_removes_its_mail() {
    let f = Fixture::new(Protocol::Imap).await;
    let inbox = f.mailbox("INBOX").await;
    f.add(&inbox, message("1", "a", 1)).await;
    f.db.account_delete(&f.account).await.unwrap();
    assert!(f.db.message_ids().await.unwrap().is_empty());
    assert!(f.db.mailboxes().await.unwrap().is_empty());
}

async fn sort_all(db: &Database) {
    let unsorted = db.messages_unsorted(500).await.unwrap();
    let sorted: Vec<_> = unsorted
        .into_iter()
        .map(|message| Sorted {
            id: message.id,
            list: Some(message.evidence.list.clone()),
            classification: message
                .sent_to
                .is_none()
                .then(|| message.evidence.classify(PrioritySignals::default())),
        })
        .collect();
    db.sorting_save(&sorted).await.unwrap();
}

fn from(email: &str, message: Envelope) -> Envelope {
    Envelope { from: Address::new("", email), ..message }
}

#[tokio::test]
async fn senders_are_sorted_corrected_and_grouped() {
    let f = Fixture::new(Protocol::Imap).await;
    let inbox = f.mailbox("INBOX").await;
    let list = ListInfo { unsubscribe: vec!["https://x.example/off".into()], ..Default::default() };
    for (uid, subject, at) in [("1", "Issue 1", 1), ("2", "Issue 2", 2), ("3", "Issue 2", 3)] {
        let issue = Envelope { list: list.clone(), ..message(uid, subject, at) };
        f.add(&inbox, from("Paper@x.example", issue)).await;
    }
    let letter = f.add(&inbox, from("bo@x.example", message("4", "Hello", 4))).await;
    sort_all(&f.db).await;
    assert!(f.db.messages_unsorted(10).await.unwrap().is_empty());

    let view = |category| MailView::Category { category };
    assert_eq!(f.list(view(Category::People), "").await, ["Hello"]);
    assert_eq!(f.list(view(Category::Newsletters), "").await.len(), 2, "one row per conversation");
    assert!(f.list(MailView::Priority, "").await.is_empty());
    let newsletters = f.db.newsletters().await.unwrap();
    assert_eq!(newsletters.len(), 1);
    assert_eq!((newsletters[0].total, newsletters[0].repeated), (3, 1));
    assert_eq!((newsletters[0].in_inbox, newsletters[0].last_subject.as_str()), (3, "Issue 2"));
    let links = f.db.unsubscribe_links("paper@X.example").await.unwrap();
    assert_eq!(links, ["https://x.example/off"]);

    // What a rule decided holds until the person decides.
    f.db.category_fix(&letter, Category::Travel, "Rule: x").await.unwrap();
    f.db.sorting_reset(None).await.unwrap();
    sort_all(&f.db).await;
    assert_eq!(f.list(view(Category::Travel), "").await, ["Hello"]);
    let preference = SenderPreference {
        email: "BO@x.example".into(),
        category: Some(Category::Work),
        priority: Some(true),
        not_spam: false,
    };
    f.db.sender_preference_save(&preference).await.unwrap();
    sort_all(&f.db).await;
    assert_eq!(f.list(view(Category::Work), "").await, ["Hello"]);
    assert_eq!(f.list(MailView::Priority, "").await, ["Hello"]);
    assert_eq!(f.db.priority_unread().await.unwrap(), 1);
    let detail = f.db.message(&letter).await.unwrap();
    assert!(!detail.category_reason.is_empty() && !detail.priority_reason.is_empty());
}

#[tokio::test]
async fn follow_ups_end_when_the_right_person_answers() {
    let f = Fixture::new(Protocol::Imap).await;
    let inbox = f.mailbox("INBOX").await;
    let question = Envelope {
        to: vec![Address::new("Bo", "bo@x.example")],
        ..from("me@example.com", message("1", "Lamp?", 10))
    };
    let sent = f.add(&inbox, question).await;
    let mine = f.add(&inbox, from("cy@x.example", message("2", "Yours", 11))).await;
    sort_all(&f.db).await;
    let reply = f.db.follow_up_set(&sent, FollowUpKind::Reply, 100, "").await.unwrap();
    f.db.follow_up_set(&mine, FollowUpKind::Respond, 200, "call first").await.unwrap();
    assert_eq!(
        f.db.follow_up_set(&sent, FollowUpKind::Reply, 150, "").await.unwrap(),
        reply,
        "a message has one open follow-up"
    );

    let open = f.db.follow_ups_open().await.unwrap();
    assert_eq!((open.len(), open[0].people[0].email.as_str()), (2, "bo@x.example"));
    assert_eq!(f.db.next_follow_up().await.unwrap(), Some(150));
    assert_eq!(f.db.follow_ups_remind(160).await.unwrap(), std::slice::from_ref(&reply));
    assert!(f.db.follow_ups_remind(160).await.unwrap().is_empty(), "announced once");

    let answer = |uid: &str, email: &str, automatic| Envelope {
        references: vec!["Lamp?@example.com".into()],
        list: ListInfo { automatic, ..Default::default() },
        ..from(email, message(uid, "Re: Lamp?", 20))
    };
    f.add(&inbox, answer("3", "bo@x.example", true)).await;
    f.add(&inbox, answer("4", "me@example.com", false)).await;
    sort_all(&f.db).await;
    assert_eq!(f.db.follow_ups_settle().await.unwrap(), 0, "neither a machine nor I count");
    f.add(&inbox, answer("5", "bo@x.example", false)).await;
    sort_all(&f.db).await;
    assert_eq!(f.db.follow_ups_settle().await.unwrap(), 1);
    assert_eq!(f.db.follow_ups_resolved(10).await.unwrap()[0].state, FollowUpState::Answered);
    let profile = f.db.person("bo@x.example").await.unwrap();
    assert_eq!((profile.received, profile.sent, profile.follow_ups.len()), (2, 1, 1));
    assert_eq!(f.db.people("bo", 10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn the_timeline_and_attachments_show_what_is_stored() {
    let f = Fixture::new(Protocol::Imap).await;
    let inbox = f.mailbox("INBOX").await;
    let id = f.add(&inbox, from("bo@x.example", message("1", "Plans", 10))).await;
    let waiting = Envelope { has_attachments: true, ..message("2", "Later", 20) };
    f.add(&inbox, from("cy@x.example", waiting)).await;
    let file = |name: &str, size, inline| ParsedAttachment {
        part: 1,
        name: name.into(),
        mime: "application/octet-stream".into(),
        size,
        content_id: None,
        inline,
    };
    let attachments =
        vec![file("plan_1.pdf", 5, false), file("a.zip", 9, false), file("i.png", 1, true)];
    f.db.body_save(&id, &ParsedBody { attachments, ..Default::default() }).await.unwrap();
    f.db.activity_add(ActivityKind::AccountConnected, Some(&f.account), "Work").await.unwrap();

    let files = async |change: &dyn Fn(&mut AttachmentRequest)| {
        let mut request = AttachmentRequest {
            search: String::new(),
            kind: None,
            account_id: None,
            sender: None,
            thread_id: None,
            since: None,
            before: None,
            sort: AttachmentSort::Newest,
            offset: 0,
            limit: 50,
        };
        change(&mut request);
        let found = f.db.attachments(&request).await.unwrap();
        found.into_iter().map(|file| file.name).collect::<Vec<_>>()
    };
    assert_eq!(files(&|_| {}).await, ["", "a.zip", "plan_1.pdf"], "the first is not downloaded");
    assert_eq!(files(&|r| r.kind = Some(AttachmentKind::Pdf)).await, ["plan_1.pdf"]);
    assert!(files(&|r| r.kind = Some(AttachmentKind::Other)).await.is_empty());
    assert_eq!(files(&|r| r.search = "n_1".into()).await, ["plan_1.pdf"]);
    assert_eq!(files(&|r| r.sender = Some("BO@x.example".into())).await.len(), 2);

    let timeline = async |kinds: &[TimelineKind], person: &str| {
        let request = TimelineRequest {
            kinds: kinds.to_vec(),
            account_id: None,
            person: person.into(),
            since: None,
            before: None,
            limit: 50,
        };
        let entries = f.db.timeline(&request).await.unwrap();
        entries.into_iter().map(|entry| entry.detail).collect::<Vec<_>>()
    };
    assert_eq!(timeline(&[], "").await, ["Work", "Later", "Plans"]);
    assert_eq!(timeline(&[TimelineKind::Received], "bo").await, ["Plans"]);
    assert_eq!(timeline(&[TimelineKind::Account], "").await, ["Work"]);
    assert!(f.db.announce_once("mail/1").await.unwrap());
    assert!(!f.db.announce_once("mail/1").await.unwrap());
    assert_eq!(f.list(MailView::Everything { account_id: None }, "filename:plan").await, ["Plans"]);
}

#[tokio::test]
async fn statistics_count_days_senders_and_kinds_without_junk() {
    let f = Fixture::new(Protocol::Imap).await;
    let inbox = f.mailbox("INBOX").await;
    let trash = f.mailbox("Trash").await;
    f.add(&inbox, message("1", "too early", 99)).await;
    f.add(&inbox, message("2", "first day", 100)).await;
    f.add(&inbox, message("3", "second day", 200)).await;
    f.add(&inbox, message("4", "second day too", 299)).await;
    f.add(&inbox, message("5", "too late", 300)).await;
    let own = Envelope { from: Address::new("Me", "ME@example.com"), ..message("6", "mine", 250) };
    f.add(&inbox, own).await;
    f.add(&trash, message("1", "deleted", 250)).await;

    let request = StatisticsRequest { days: vec![100, 200, 300], since: 200 };
    let counted = f.db.statistics(&request).await.unwrap();
    assert_eq!(counted.received, [1, 2]);
    assert_eq!(counted.sent, [0, 1]);
    let ann = SenderCount { sender: Address::new("Ann Lee", "ann@example.com"), count: 2 };
    assert_eq!(counted.senders, [ann]);
    assert!(counted.categories.is_empty(), "nothing has been sorted yet");
    let none = StatisticsRequest { days: vec![], since: 0 };
    assert!(f.db.statistics(&none).await.unwrap().received.is_empty());
}
