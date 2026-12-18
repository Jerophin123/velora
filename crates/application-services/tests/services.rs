#![allow(clippy::unwrap_used, clippy::panic)]

use std::{sync::Arc, time::Duration};

use velora_application_services::{
    ErrorKind, Services,
    accounts::SignInProof,
    assistant::{AssistantTask, ChatRole, ChatTurn, RewriteStyle, WriteTone},
    compose::QuickReply,
    mail::MessageAction,
    reading::Reading,
    workspace::{AttachmentPreview, CleanUp},
};
use velora_auth::{MemoryStore, OAuthClient, OAuthClients, RedirectHost, Vault};
use velora_domain::*;
use velora_protocol_core::Tls;
use velora_settings::{AppSettings, AssistantMode};
use velora_storage::{Database, FileStore};
use velora_test_servers::{PASSWORD, TestServer, USER, mail};

struct Fixture {
    db: Database,
    dir: tempfile::TempDir,
    server: TestServer,
    services: Services,
}

fn proof(password: &str) -> SignInProof {
    SignInProof::Password { password: password.into() }
}

impl Fixture {
    async fn new() -> Self {
        let server = TestServer::start().await;
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("velora.sqlite3")).await.unwrap();
        let files = FileStore::new(dir.path().join("files"));
        let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
        let mut clients = OAuthClients::default();
        clients.insert(
            Provider::Google,
            OAuthClient {
                client_id: "velora-test".into(),
                client_secret: None,
                authorize_url: "https://localhost/authorize".into(),
                token_url: format!("https://localhost:{}/token", server.jmap),
                scopes: "mail".into(),
                redirect_host: RedirectHost::Ip,
            },
        );
        let vault = Vault::new(Arc::new(MemoryStore::default()), tls.clone(), clients);
        let services = Services::new(db.clone(), files, vault, tls);
        services.engine().start().await.unwrap();
        Self { db, dir, server, services }
    }

    fn config(&self) -> AccountConfig {
        AccountConfig {
            name: "Work".into(),
            email: USER.into(),
            provider: Provider::Custom,
            protocol: Protocol::Imap,
            auth: AuthMethod::Password,
            username: USER.into(),
            incoming: Endpoint::new("localhost", self.server.imap, Security::Tls),
            outgoing: Some(Endpoint::new("localhost", self.server.smtp, Security::Tls)),
            outgoing_sign_in: OutgoingSignIn::Same,
            outgoing_username: String::new(),
            sync_days: 10_000,
            delete_after_days: None,
        }
    }

    async fn with_account() -> Self {
        let f = Self::new().await;
        f.services.account_add(f.config(), proof(PASSWORD), None, "Ann Lee").await.unwrap();
        f
    }

    async fn list(&self, role: MailboxRole) -> Vec<MessageSummary> {
        let request = ListRequest {
            view: MailView::Unified { role },
            filter: ListFilter::All,
            query: String::new(),
            after: None,
            limit: 100,
        };
        self.services.messages_list(request).await.unwrap().messages
    }

    async fn arrives(&self, role: MailboxRole, subject: &str) -> MessageId {
        for _ in 0..400 {
            let found = self.list(role).await.into_iter().find(|m| m.subject == subject);
            if let Some(found) = found
                && self.services.message_open(&found.id).await.unwrap().detail.body
                    == BodyState::Present
            {
                return found.id;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("{subject} never arrived");
    }
}

#[tokio::test]
async fn accounts_are_checked_before_they_are_added_or_changed() {
    let f = Fixture::new().await;
    let error =
        f.services.account_add(f.config(), proof("hunter-2"), None, "Ann").await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Auth);
    assert!(error.message.starts_with("Incoming mail (localhost)"), "{}", error.message);
    assert!(!error.message.contains("hunter-2"));
    assert!(f.services.accounts().await.unwrap().is_empty());

    let info = f.services.account_add(f.config(), proof(PASSWORD), None, "Ann").await.unwrap();
    assert_eq!(info.identities[0].name, "Ann");
    assert!(f.services.account_add(f.config(), proof(PASSWORD), None, "Ann").await.is_err());

    let mut broken = f.config();
    broken.incoming.port = 1;
    assert!(f.services.account_update(&info.account.id, broken, None, None).await.is_err());
    f.services.account_check(&info.account.id).await.unwrap();
    f.services.account_remove(&info.account.id).await.unwrap();
    assert!(f.services.accounts().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_browser_sign_in_becomes_an_account() {
    let f = Fixture::new().await;
    let suggestion = f.services.account_suggest("ann@gmail.com", None, None).await.unwrap();
    assert_eq!(suggestion.sign_in, [AuthMethod::OAuth, AuthMethod::Password]);
    // Without a registration there is no way to sign in, and that must be visible.
    let microsoft = f.services.account_suggest("ann@outlook.com", None, None).await.unwrap();
    assert!(microsoft.sign_in.is_empty());

    let started = f.services.sign_in_start(Provider::Google, USER).await.unwrap();
    let url = url::Url::parse(&started.url).unwrap();
    let query: std::collections::HashMap<_, _> = url.query_pairs().into_owned().collect();
    f.server.store().challenge = query["code_challenge"].clone();
    let browser = async {
        let redirect = url::Url::parse(&query["redirect_uri"]).unwrap();
        let mut stream =
            tokio::net::TcpStream::connect(("127.0.0.1", redirect.port().unwrap())).await.unwrap();
        let request =
            format!("GET /?code=good-code&state={} HTTP/1.1\r\nHost: x\r\n\r\n", query["state"]);
        tokio::io::AsyncWriteExt::write_all(&mut stream, request.as_bytes()).await.unwrap();
        let mut answer = Vec::new();
        let _ = tokio::io::AsyncReadExt::read_to_end(&mut stream, &mut answer).await;
    };
    let (finished, ()) = tokio::join!(f.services.sign_in_finish(&started.sign_in_id), browser);
    finished.unwrap();
    let config =
        AccountConfig { provider: Provider::Google, auth: AuthMethod::OAuth, ..f.config() };
    let proof = SignInProof::Browser { sign_in_id: started.sign_in_id.clone() };
    f.services.account_add(config.clone(), proof, None, "Ann").await.unwrap();
    // A sign-in belongs to one account only.
    let again = SignInProof::Browser { sign_in_id: started.sign_in_id };
    let other = AccountConfig { email: "other@localhost".into(), ..config };
    assert_eq!(
        f.services.account_add(other, again, None, "").await.unwrap_err().kind,
        ErrorKind::Auth
    );
}

#[tokio::test]
async fn replies_and_forwards_take_what_they_need() {
    let f = Fixture::with_account().await;
    let raw = format!(
        "From: \"Bo <b>\" <bo@x.example>\r\nTo: {USER}, cy@x.example\r\nCc: di@x.example\r\nSubject: Lamp\r\n\
         Message-ID: <lamp@x>\r\nReferences: <first@x>\r\nMIME-Version: 1.0\r\n\
         Content-Type: multipart/mixed; boundary=b\r\n\r\n--b\r\nContent-Type: text/html\r\n\r\n\
         <p>Is it <b>brass</b>?</p>\r\n--b\r\nContent-Type: application/pdf; name=\"../plan.pdf\"\r\n\
         Content-Disposition: attachment\r\n\r\nPDF\r\n--b--\r\n"
    );
    f.server.deliver("INBOX", &raw);
    let id = f.arrives(MailboxRole::Inbox, "Lamp").await;

    let reply =
        f.services.draft_create(ComposeKind::ReplyAll, Some(&id), None, "Monday").await.unwrap();
    let emails = |list: &[Address]| list.iter().map(|a| a.email.clone()).collect::<Vec<_>>();
    assert_eq!(emails(&reply.content.to), ["bo@x.example"]);
    assert_eq!(emails(&reply.content.cc), ["cy@x.example", "di@x.example"]);
    assert_eq!(reply.content.subject, "Re: Lamp");
    assert!(
        reply.content.html.contains("<blockquote><p>Is it brass?</p></blockquote>"),
        "{}",
        reply.content.html
    );
    assert!(reply.content.html.contains("&lt;b&gt;"), "{}", reply.content.html);

    f.services.draft_send(&reply.id, None).await.unwrap();
    let sent = f.arrives(MailboxRole::Sent, "Re: Lamp").await;
    assert!(f.services.draft(&reply.id).await.is_err());
    let raw = f.server.store().sent[0].raw.clone();
    assert!(raw.contains("In-Reply-To: <lamp@x>"), "{raw}");
    assert!(raw.contains("<first@x> <lamp@x>") || raw.contains("<first@x>\r\n\t<lamp@x>"), "{raw}");
    assert!(f.services.message_open(&id).await.unwrap().detail.summary.answered);
    assert_eq!(f.services.conversation(&sent).await.unwrap().len(), 2);

    let forward =
        f.services.draft_create(ComposeKind::Forward, Some(&id), None, "Monday").await.unwrap();
    assert_eq!(forward.attachments[0].name, "plan.pdf");
    let error = f.services.draft_send(&forward.id, None).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Validation);
}

#[tokio::test]
async fn a_notification_can_be_answered() {
    let f = Fixture::with_account().await;
    let deliver = |subject: &str, more: &str| {
        let raw = format!(
            "From: Bo <bo@x.example>\r\nTo: {USER}\r\nSubject: {subject}\r\n{more}\
             Message-ID: <{subject}@x>\r\n\r\nShall we?\r\n"
        );
        f.server.deliver("INBOX", &raw);
    };
    deliver("Lunch", "");
    let id = f.arrives(MailboxRole::Inbox, "Lunch").await;
    let sent = f.services.quick_reply(&id, "Yes <b>please</b>", "Monday", None).await.unwrap();
    assert_eq!(sent, QuickReply::Queued);
    f.arrives(MailboxRole::Sent, "Re: Lunch").await;
    let raw = f.server.store().sent[0].raw.clone();
    assert!(raw.contains("Yes <b>please</b>") && raw.contains("In-Reply-To: <Lunch@x>"), "{raw}");

    // Nothing leaves when there is nothing to say, or when the answer would go somewhere else.
    let review = |result: QuickReply| match result {
        QuickReply::Review(draft) => draft,
        QuickReply::Queued => panic!("it was sent"),
    };
    let empty = f.services.quick_reply(&id, "  ", "Monday", None).await.unwrap();
    assert_eq!(f.services.draft(&review(empty)).await.unwrap().state, DraftState::Editing);
    deliver("Prize", "Reply-To: eve@x.example\r\n");
    let id = f.arrives(MailboxRole::Inbox, "Prize").await;
    let other = f.services.quick_reply(&id, "Here it is", "Monday", None).await.unwrap();
    let kept = f.services.draft(&review(other)).await.unwrap();
    assert_eq!(kept.state, DraftState::Editing);
    assert_eq!(kept.content.to[0].email, "eve@x.example");
    assert!(kept.content.text.contains("Here it is"));
    assert_eq!(f.server.store().sent.len(), 1);
}

#[tokio::test]
async fn sending_can_be_taken_back() {
    let f = Fixture::with_account().await;
    let draft = f
        .services
        .draft_from_link(
            "mailto:bo+x@x.example?subject=Hi%20there&body=One%0ATwo&attach=/etc/passwd",
        )
        .await
        .unwrap();
    assert_eq!(draft.content.to[0].email, "bo+x@x.example");
    assert_eq!(draft.content.subject, "Hi there");
    assert!(draft.content.html.starts_with("<p>One</p><p>Two</p>"));
    assert!(draft.attachments.is_empty());

    f.services.draft_send(&draft.id, Some(now_ms() + 60_000)).await.unwrap();
    assert!(f.services.draft_save(&draft.id, draft.content.clone()).await.is_err());
    let back = f.services.draft_unsend(&draft.id).await.unwrap();
    assert_eq!(back.state, DraftState::Editing);

    let file = f.dir.path().join("note.txt");
    std::fs::write(&file, "hello").unwrap();
    let with = f.services.draft_attach(&draft.id, &[file]).await.unwrap();
    assert_eq!((with.attachments[0].name.as_str(), with.attachments[0].size), ("note.txt", 5));
    let foreign: AttachmentId = "../velora.sqlite3".to_owned().into();
    f.services.draft_detach(&draft.id, &foreign).await.unwrap();
    assert!(f.dir.path().join("velora.sqlite3").exists());
    f.services.draft_delete(&draft.id).await.unwrap();
    assert!(f.server.store().sent.is_empty());
}

#[tokio::test]
async fn actions_can_be_undone() {
    let f = Fixture::with_account().await;
    f.server.deliver("INBOX", &mail("Bo <bo@x.example>", "One", "x"));
    let id = f.arrives(MailboxRole::Inbox, "One").await;
    let ids = [id];
    let result = f.services.messages_act(&ids, &MessageAction::Archive, None).await.unwrap();
    assert_eq!(f.list(MailboxRole::Archive).await.len(), 1);
    for back in result.undo {
        let action = MessageAction::Move { mailbox_id: back.mailbox_id };
        f.services.messages_act(&back.ids, &action, None).await.unwrap();
    }
    assert_eq!(f.list(MailboxRole::Inbox).await.len(), 1);
    assert!(f.list(MailboxRole::Archive).await.is_empty());
    let past = MessageAction::Snooze { until: Some(1) };
    assert!(f.services.messages_act(&ids, &past, None).await.is_err());
}

#[tokio::test]
async fn encrypted_mail_round_trips_and_is_never_stored_readable() {
    let f = Fixture::with_account().await;
    let identity = f.services.accounts().await.unwrap()[0].identities[0].id.clone();
    let mut draft = f.services.draft_create(ComposeKind::New, None, None, "").await.unwrap();
    draft.content.to = vec![Address::new("", USER)];
    draft.content.subject = "Plan".into();
    draft.content.html = "<p>The <strong>heron</strong> flies at noon</p>".into();
    draft.content.sign = true;
    draft.content.encrypt = true;
    f.services.draft_save(&draft.id, draft.content).await.unwrap();
    let error = f.services.draft_send(&draft.id, None).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Crypto);

    f.services.key_generate(&identity).await.unwrap();
    f.services.draft_send(&draft.id, None).await.unwrap();
    let id = f.arrives(MailboxRole::Sent, "Plan").await;
    let sent = f.server.store().sent[0].raw.clone();
    assert!(sent.contains("multipart/encrypted") && !sent.contains("heron"));

    f.services.sender_trust(USER, true).await.unwrap();
    let opened = f.services.message_open(&id).await.unwrap();
    assert!(!opened.show_remote, "encrypted messages never load images by themselves");
    let opened = opened.detail;
    assert!(opened.text.contains("heron"), "{:?}", opened.crypto);
    let crypto = opened.crypto.unwrap();
    assert!(matches!(crypto.signature, Some(SignatureStatus::Valid { .. })), "{crypto:?}");
    assert!(
        f.services
            .message_document(&id, Reading::default())
            .await
            .unwrap()
            .unwrap()
            .html
            .contains("<strong>heron")
    );

    let key = f.services.keys().await.unwrap().remove(0);
    f.services.key_delete(&key.fingerprint).await.unwrap();
    let locked = f.services.message_open(&id).await.unwrap().detail;
    assert!(locked.crypto.unwrap().decryption_error.is_some() && !locked.text.contains("heron"));

    // Not even the sent draft may leave its text behind, in the database or in any file.
    f.services.engine().shutdown().await;
    f.db.close().await;
    let mut pending = vec![f.dir.path().to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            if entry.path().is_dir() {
                pending.push(entry.path());
            } else {
                let content = std::fs::read(entry.path()).unwrap();
                assert!(!content.windows(5).any(|w| w == b"heron"), "{}", entry.path().display());
            }
        }
    }
}

#[tokio::test]
async fn html_mail_is_served_with_a_strict_policy() {
    let f = Fixture::with_account().await;
    let raw = "From: n@x.example\r\nTo: ann@localhost\r\nSubject: Pictures\r\nContent-Type: multipart/related; boundary=b\r\n\r\n\
         --b\r\nContent-Type: text/html\r\n\r\n<img src=\"cid:a@b\"><img src=\"https://t.example/p.gif\"><script>x</script>\r\n\
         --b\r\nContent-Type: image/png\r\nContent-ID: <a@b>\r\n\r\nPNG\r\n--b--\r\n";
    f.server.deliver("INBOX", raw);
    let id = f.arrives(MailboxRole::Inbox, "Pictures").await;
    let page = f.services.message_document(&id, Reading::default()).await.unwrap().unwrap();
    assert!(!page.html.contains("<script>"));
    assert!(page.policy.contains("default-src 'none'; img-src 'self' data:;"), "{}", page.policy);
    assert!(
        f.services
            .message_document(&id, Reading { images: true, ..Default::default() })
            .await
            .unwrap()
            .unwrap()
            .policy
            .contains("https:")
    );
    let image = f.services.message_image(&id, "a@b").await.unwrap().unwrap();
    assert_eq!((image.mime.as_str(), image.data.as_slice()), ("image/png", b"PNG".as_slice()));
    assert!(!f.services.message_open(&id).await.unwrap().show_remote);
    f.services.sender_trust("n@x.example", true).await.unwrap();
    assert!(f.services.message_open(&id).await.unwrap().show_remote);
}

#[tokio::test]
async fn mail_that_an_older_version_stored_is_read_again() {
    let f = Fixture::with_account().await;
    let raw = "From: n@x.example\r\nTo: ann@localhost\r\nSubject: Styled\r\nContent-Type: text/html\r\n\r\n\
         <title>T</title><style>.a{color:#fff}</style><body bgcolor=\"#202020\"><p class=\"a\">Hi</p></body>\r\n";
    f.server.deliver("INBOX", raw);
    let id = f.arrives(MailboxRole::Inbox, "Styled").await;
    let options =
        sqlx::sqlite::SqliteConnectOptions::new().filename(f.dir.path().join("velora.sqlite3"));
    let pool = sqlx::SqlitePool::connect_with(options).await.unwrap();
    sqlx::query("UPDATE message_bodies SET html = '<p>Hi</p>', reading = 0")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    f.services.message_open(&id).await.unwrap();
    let dark = Reading { dark: true, ..Default::default() };
    let page = f.services.message_document(&id, dark).await.unwrap().unwrap().html;
    assert!(page.contains("<style>.a{color:#fff;}</style><body bgcolor=\"#202020\">"), "{page}");
    assert!(!page.contains("invert("), "a dark message stays as it is");
    f.server.deliver("INBOX", &raw.replace("#202020", "#fafafa").replace("Styled", "Light"));
    let id = f.arrives(MailboxRole::Inbox, "Light").await;
    let page = f.services.message_document(&id, dark).await.unwrap().unwrap().html;
    assert!(page.contains("invert("));
}

#[tokio::test]
async fn a_backup_can_be_restored_and_a_damaged_one_is_refused() {
    let f = Fixture::with_account().await;
    f.server.deliver("INBOX", &mail("Bo <bo@x.example>", "One", "x"));
    f.arrives(MailboxRole::Inbox, "One").await;
    let target = f.dir.path().join("backups");
    std::fs::create_dir(&target).unwrap();
    let backup = f.services.backup(&target, "VELORA backup").await.unwrap();
    assert!(f.services.backup(&target, "VELORA backup").await.is_err(), "must not overwrite");

    let staging = f.dir.path().join("restore");
    f.services.restore_prepare(&backup, &staging).await.unwrap();
    let restored = Database::open(&staging.join("velora.sqlite3")).await.unwrap();
    assert_eq!(restored.message_count().await.unwrap(), 1);
    assert_eq!(restored.accounts().await.unwrap().len(), 1);
    restored.close().await;

    std::fs::write(backup.join("velora.sqlite3"), vec![b'x'; 9000]).unwrap();
    let error = f.services.restore_prepare(&backup, &staging).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Validation);
    assert!(!staging.exists());
    assert!(f.services.integrity_check().await.unwrap().is_empty());
}

#[tokio::test]
async fn plain_text_stays_exactly_as_written() {
    let f = Fixture::with_account().await;
    let draft = f.services.draft_create(ComposeKind::New, None, None, "").await.unwrap();
    let content = DraftContent {
        to: vec![Address::new("", "bo@x.example")],
        subject: "Table".into(),
        html: String::new(),
        text: "a <b>  c\n\n\nlast".into(),
        ..draft.content
    };
    let saved = f.services.draft_save(&draft.id, content).await.unwrap();
    assert_eq!(
        (saved.content.html.as_str(), saved.content.text.as_str()),
        ("", "a <b>  c\n\n\nlast")
    );
    f.services.draft_send(&draft.id, None).await.unwrap();
    f.arrives(MailboxRole::Sent, "Table").await;
    let raw = f.server.store().sent[0].raw.clone();
    assert!(!raw.contains("text/html") && raw.contains("a <b>  c\r\n\r\n\r\nlast"), "{raw}");
}

#[tokio::test]
async fn formatted_text_looks_the_same_to_whoever_receives_it() {
    let f = Fixture::with_account().await;
    let draft = f.services.draft_create(ComposeKind::New, None, None, "").await.unwrap();
    let content = DraftContent {
        to: vec![Address::new("", "bo@x.example")],
        subject: "Gap".into(),
        html: "<p><strong>a</strong></p><p></p><p>b</p>".into(),
        ..draft.content
    };
    f.services.draft_save(&draft.id, content).await.unwrap();
    f.services.draft_send(&draft.id, None).await.unwrap();
    f.arrives(MailboxRole::Sent, "Gap").await;
    let raw = f.server.store().sent[0].raw.replace("=\r\n", "").replace("=3D", "=");
    let expected = "<p style=\"margin:0\"><strong>a</strong></p><p style=\"margin:0\"><br></p><p style=\"margin:0\">b</p>";
    assert!(raw.contains(expected), "{raw}");
}

#[tokio::test]
async fn old_servers_without_encryption_work_when_chosen() {
    let f = Fixture::new().await;
    f.server.store().plain = true;
    for (protocol, port) in
        [(Protocol::Imap, f.server.imap_starttls), (Protocol::Pop3, f.server.pop3_starttls)]
    {
        let config = AccountConfig {
            email: format!("{}@localhost", protocol.as_str()),
            protocol,
            incoming: Endpoint::new("localhost", port, Security::None),
            outgoing: Some(Endpoint::new("localhost", f.server.smtp_starttls, Security::None)),
            ..f.config()
        };
        let info =
            f.services.account_add(config.clone(), proof(PASSWORD), None, "Ann").await.unwrap();
        assert_eq!(info.account.config, config);
        // Asking for encryption never ends in a connection without it.
        let strict = AccountConfig {
            incoming: Endpoint::new("localhost", port, Security::StartTls),
            ..config
        };
        let id = &info.account.id;
        assert!(f.services.account_update(id, strict, None, None).await.is_err());
    }
}

#[tokio::test]
async fn the_outgoing_server_can_have_its_own_sign_in_or_none() {
    let f = Fixture::new().await;
    f.server.store().smtp_sign_in = Some(("relay".into(), "other".into()));
    let error = f.services.account_add(f.config(), proof(PASSWORD), None, "").await.unwrap_err();
    assert!(error.message.starts_with("Outgoing mail (localhost)"), "{}", error.message);

    let own = AccountConfig {
        outgoing_sign_in: OutgoingSignIn::Own,
        outgoing_username: "relay".into(),
        ..f.config()
    };
    let add = |password: Option<&str>| {
        f.services.account_add(own.clone(), proof(PASSWORD), password.map(str::to_owned), "Ann")
    };
    assert_eq!(add(None).await.unwrap_err().kind, ErrorKind::Validation);
    assert_eq!(add(Some("wrong")).await.unwrap_err().kind, ErrorKind::Auth);
    let id = add(Some("other")).await.unwrap().account.id;

    let send = async |subject: &str| {
        let draft = f.services.draft_create(ComposeKind::New, None, None, "").await.unwrap();
        let content = DraftContent {
            to: vec![Address::new("", "bo@x.example")],
            subject: subject.into(),
            ..draft.content
        };
        f.services.draft_save(&draft.id, content).await.unwrap();
        f.services.draft_send(&draft.id, None).await.unwrap();
        f.arrives(MailboxRole::Sent, subject).await;
    };
    send("With its own password").await;
    // Other changes keep the stored password.
    let renamed = AccountConfig { name: "Renamed".into(), ..own.clone() };
    f.services.account_update(&id, renamed, None, None).await.unwrap();
    f.services.account_check(&id).await.unwrap();

    f.server.store().relay = true;
    let open = AccountConfig { outgoing_sign_in: OutgoingSignIn::None, ..f.config() };
    f.services.account_update(&id, open, None, None).await.unwrap();
    send("Without any").await;
    assert_eq!(f.server.store().sent.len(), 2);
    // The password that is no longer needed is gone.
    f.server.store().relay = false;
    assert!(f.services.account_update(&id, own, None, None).await.is_err());
}

#[tokio::test]
async fn follow_ups_are_proposed_for_questions_only() {
    let f = Fixture::with_account().await;
    f.server.store().epoch = u64::try_from(now_ms() / 1000 - 3600).unwrap();
    f.server.deliver("INBOX", &mail("Ben <ben@example.org>", "Plan", "Can you join on Friday?"));
    f.server.deliver("INBOX", &mail("Ben <ben@example.org>", "Thanks", "That was great."));
    let plan = f.arrives(MailboxRole::Inbox, "Plan").await;
    f.arrives(MailboxRole::Inbox, "Thanks").await;
    f.services.engine().sort_now().await.unwrap();

    let found = f.services.follow_up_suggestions().await.unwrap();
    assert_eq!(found.iter().map(|s| s.message.subject.as_str()).collect::<Vec<_>>(), ["Plan"]);
    assert_eq!(found[0].kind, FollowUpKind::Respond);

    let past = f.services.follow_up_set(&plan, FollowUpKind::Respond, 1, "").await.unwrap_err();
    assert_eq!(past.kind, ErrorKind::Validation);
    let tomorrow = now_ms() + 86_400_000;
    f.services.follow_up_set(&plan, FollowUpKind::Respond, tomorrow, " ask Ann ").await.unwrap();
    assert!(f.services.follow_up_suggestions().await.unwrap().is_empty());
    let open = f.services.follow_ups().await.unwrap().open;
    assert_eq!((open.len(), open[0].note.as_str()), (1, "ask Ann"));
    f.services.follow_up_resolve(&open[0].id, true).await.unwrap();
    let all = f.services.follow_ups().await.unwrap();
    assert_eq!((all.open.len(), all.resolved.len()), (0, 1));
}

#[tokio::test]
async fn newsletters_are_tidied_and_senders_corrected() {
    let f = Fixture::with_account().await;
    for issue in 1..=3 {
        let raw = mail("News <news@example.org>", &format!("Issue {issue}"), "Hello").replacen(
            "Subject:",
            "List-Id: <news.example.org>\r\nList-Unsubscribe: <https://example.org/off>, <javascript:x>\r\nSubject:",
            1,
        );
        f.server.deliver("INBOX", &raw);
        f.arrives(MailboxRole::Inbox, &format!("Issue {issue}")).await;
    }
    f.services.engine().sort_now().await.unwrap();
    let found = f.services.newsletters().await.unwrap();
    assert_eq!((found.len(), found[0].total, found[0].in_inbox), (1, 3, 3));
    let links = f.services.unsubscribe_links("news@example.org").await.unwrap();
    assert_eq!(links, ["https://example.org/off"]);

    let tidied =
        f.services.newsletter_clean_up("news@example.org", CleanUp::KeepLatest).await.unwrap();
    assert_eq!(tidied.changed, 2);
    assert!(!tidied.undo.is_empty());
    assert_eq!(f.list(MailboxRole::Inbox).await.len(), 1);

    let preference = SenderPreference {
        email: " News@Example.org ".into(),
        category: Some(Category::Work),
        priority: Some(true),
        not_spam: false,
    };
    f.services.sender_preference_save(preference).await.unwrap();
    let left = f.list(MailboxRole::Inbox).await;
    assert_eq!((left[0].category, left[0].priority), (Some(Category::Work), true));
    assert_eq!(f.services.priority_unread().await.unwrap(), 1);
}

#[tokio::test]
async fn marking_spam_is_learned_and_can_be_taken_back() {
    let f = Fixture::with_account().await;
    for (from, subject) in [
        ("Eve <eve@example.org>", "One"),
        ("Eve <eve@example.org>", "Two"),
        ("Ben <ben@example.org>", "Lunch"),
    ] {
        f.server.deliver("INBOX", &mail(from, subject, "Hello"));
        f.arrives(MailboxRole::Inbox, subject).await;
    }
    f.services.engine().sort_now().await.unwrap();
    let kind = async |subject: &str| {
        let all: Vec<_> = f
            .list(MailboxRole::Inbox)
            .await
            .into_iter()
            .chain(f.list(MailboxRole::Junk).await)
            .collect();
        all.into_iter().find(|m| m.subject == subject).unwrap().category.unwrap()
    };
    assert_eq!(kind("Two").await, Category::People);
    let one = f.arrives(MailboxRole::Inbox, "One").await;
    let marked = f
        .services
        .messages_act(std::slice::from_ref(&one), &MessageAction::Junk, None)
        .await
        .unwrap();
    assert_eq!((kind("One").await, kind("Two").await), (Category::Spam, Category::Spam));
    assert_eq!(kind("Lunch").await, Category::People);
    assert_eq!(f.list(MailboxRole::Inbox).await.len(), 2, "nothing else is moved");
    let kinds = f.services.inbox_kinds().await.unwrap();
    let count = |category| kinds.iter().find(|k| k.category == category).map(|k| k.total);
    assert_eq!((count(Category::Spam), count(Category::People)), (Some(1), Some(1)));

    // Undo leaves no trace.
    let back = MessageAction::Move { mailbox_id: marked.undo[0].mailbox_id.clone() };
    f.services.messages_act(std::slice::from_ref(&one), &back, None).await.unwrap();
    assert_eq!((kind("One").await, kind("Two").await), (Category::People, Category::People));
    assert!(f.services.sender_preferences().await.unwrap().is_empty());

    // "Not spam" about something the person did not mark holds from now on.
    f.server.deliver("Junk", &mail("Dan <dan@example.org>", "Offer", "Hello"));
    f.services.engine().sync_now(None);
    let offer = f.arrives(MailboxRole::Junk, "Offer").await;
    f.services.messages_act(&[offer], &MessageAction::Inbox, None).await.unwrap();
    assert_eq!(kind("Offer").await, Category::People);
    assert!(f.services.sender_preferences().await.unwrap()[0].not_spam);

    // Someone in the contacts stays welcome, because anyone can write in their name.
    let contact = Contact {
        id: ContactId::new(),
        name: "Ben".into(),
        emails: vec!["ben@example.org".into()],
        notes: String::new(),
    };
    f.services.contact_save(contact).await.unwrap();
    let lunch = f.arrives(MailboxRole::Inbox, "Lunch").await;
    f.services.messages_act(&[lunch], &MessageAction::Junk, None).await.unwrap();
    let known = f.services.sender_preferences().await.unwrap();
    assert!(known.iter().all(|one| one.email != "ben@example.org"));
}

#[tokio::test]
async fn rules_can_be_tried_and_accounts_examined() {
    let f = Fixture::with_account().await;
    f.server.deliver("INBOX", &mail("Shop <shop@example.org>", "Your order", "Thanks"));
    f.server.deliver("INBOX", &mail("Ben <ben@example.org>", "Lunch", "Today?"));
    f.arrives(MailboxRole::Inbox, "Your order").await;
    f.arrives(MailboxRole::Inbox, "Lunch").await;
    let rule = Rule {
        id: RuleId::new(),
        name: "Orders".into(),
        enabled: false,
        account_id: None,
        match_all: true,
        conditions: vec![RuleCondition {
            field: RuleField::Subject,
            test: RuleTest::Contains,
            value: "order".into(),
        }],
        actions: vec![RuleAction::Archive],
        stop: false,
    };
    let preview = f.services.rule_preview(&rule).await.unwrap();
    assert_eq!(preview.messages.len(), 1);
    assert!(preview.checked >= 2);
    assert!(f.list(MailboxRole::Inbox).await.len() >= 2, "a preview must not change anything");

    let account = &f.services.accounts().await.unwrap()[0].account;
    let facts = f.services.account_diagnostics(&account.id).await.unwrap();
    assert!(facts.connected_at.is_some() && facts.pushes && facts.last_error.is_none());
    assert!(facts.activity.iter().any(|a| a.kind == ActivityKind::AccountConnected));
}

#[tokio::test]
async fn attachments_are_found_and_shown_only_when_harmless() {
    let f = Fixture::with_account().await;
    let part = |name: &str, mime: &str, body: &str| {
        format!(
            "--x\r\nContent-Type: {mime}\r\nContent-Disposition: attachment; filename=\"{name}\"\r\n\r\n{body}\r\n"
        )
    };
    let raw = format!(
        "From: Ben <ben@example.org>\r\nTo: {USER}\r\nSubject: Files\r\nMessage-ID: <files@example.org>\r\n\
         Date: Mon, 14 Dec 2026 10:00:00 +0000\r\nMIME-Version: 1.0\r\n\
         Content-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\nContent-Type: text/plain\r\n\r\nHere\r\n{}{}--x--\r\n",
        part("notes.txt", "text/plain", "Buy milk"),
        part("photo.png", "image/png", "<svg onload=alert(1)>"),
    );
    f.server.deliver("INBOX", &raw);
    f.arrives(MailboxRole::Inbox, "Files").await;
    let request = AttachmentRequest {
        search: "files".into(),
        kind: None,
        account_id: None,
        sender: None,
        thread_id: None,
        since: None,
        before: None,
        sort: AttachmentSort::Name,
        offset: 0,
        limit: 50,
    };
    let found = f.services.attachments(request).await.unwrap();
    assert_eq!(
        found.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
        ["notes.txt", "photo.png"]
    );
    let shown = |index: usize| f.services.attachment_preview(found[index].id.as_ref().unwrap());
    let text = AttachmentPreview::Text { text: "Buy milk".into(), cut: false };
    assert_eq!(shown(0).await.unwrap(), text);
    assert_eq!(shown(1).await.unwrap(), AttachmentPreview::None, "it only claims to be a picture");
}

#[tokio::test]
async fn the_assistant_gets_nothing_without_permission() {
    let f = Fixture::with_account().await;
    f.server.deliver("INBOX", &mail("Ben <ben@example.org>", "Plan", "Can you join?"));
    let message_id = f.arrives(MailboxRole::Inbox, "Plan").await;
    let task = AssistantTask::Summarise { message_id: message_id.clone() };
    let mut settings = AppSettings::default();
    assert!(f.services.assistant_ask(&settings, &task).await.is_err(), "it is off by default");

    settings.assistant = AssistantMode::External;
    settings.assistant_url = format!("https://localhost:{}/v1", f.server.jmap);
    settings.assistant_model = "m".into();
    let status = f.services.assistant_status(&settings).await.unwrap();
    assert!(status.needs_consent && !status.has_key && !status.local);
    let refused = f.services.assistant_ask(&settings, &task).await.unwrap_err();
    assert!(refused.message.contains("agree"), "{}", refused.message);
    let write = AssistantTask::Write {
        purpose: "Ask for a day off".into(),
        tone: WriteTone::Formal,
        recipient: String::new(),
        sender: "Ann".into(),
    };
    let refused = f.services.assistant_ask(&settings, &write).await.unwrap_err();
    assert!(refused.message.contains("agree"), "{}", refused.message);
    let question = [ChatTurn { role: ChatRole::Person, text: "What is new?".into() }];
    let refused = f.services.assistant_chat(&settings, &question, "").await.unwrap_err();
    assert!(refused.message.contains("agree"), "{}", refused.message);
    assert!(f.services.assistant_read(&message_id).await.unwrap().contains("Can you join?"));

    f.services.assistant_key_set(&settings, Some("k-1".into())).await.unwrap();
    settings.assistant_consent = status.origin;
    let status = f.services.assistant_status(&settings).await.unwrap();
    assert!(status.has_key && !status.needs_consent);
    // To answer about one conversation is not to look through the mailbox.
    assert!(status.needs_chat_consent);
    let refused = f.services.assistant_chat(&settings, &question, "").await.unwrap_err();
    assert!(refused.message.contains("agree"), "{}", refused.message);
    // Neither the agreement nor the key is valid for another address.
    settings.assistant_url = "https://elsewhere.example.org".into();
    let status = f.services.assistant_status(&settings).await.unwrap();
    assert!(!status.has_key && status.needs_consent);

    // The text of an encrypted draft stays here, even for a local assistant.
    settings.assistant = AssistantMode::Local;
    settings.assistant_url = "http://127.0.0.1:1/v1".into();
    let mut draft = f.services.draft_create(ComposeKind::New, None, None, "").await.unwrap();
    draft.content.encrypt = true;
    f.services.draft_save(&draft.id, draft.content).await.unwrap();
    let task = AssistantTask::Rewrite {
        draft_id: draft.id,
        text: "secret".into(),
        style: RewriteStyle::Shorter,
    };
    let refused = f.services.assistant_ask(&settings, &task).await.unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Crypto);
}
