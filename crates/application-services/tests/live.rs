//! Runs the main journeys against a real mail account. Never part of a normal test run.
//!
//! Use an account made for testing. The test sends one message from the account to itself and
//! permanently deletes that message at the end. It changes nothing else.
//!
//! ```sh
//! export VELORA_LIVE_EMAIL=… VELORA_LIVE_PASSWORD=…   # an app password, where the provider needs one
//! export VELORA_LIVE_PROTOCOL=jmap                    # optional: imap (default) or jmap
//! cargo test -p velora-application-services --test live -- --ignored --nocapture
//! ```
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::print_stdout)]

use std::{env, sync::Arc, time::Duration};

use velora_application_services::{Services, accounts::SignInProof, mail::MessageAction};
use velora_auth::{MemoryStore, OAuthClients, Vault};
use velora_domain::*;
use velora_protocol_core::Tls;
use velora_storage::{Database, FileStore};

async fn find(services: &Services, role: MailboxRole, subject: &str) -> Option<MessageSummary> {
    let request = ListRequest {
        view: MailView::Unified { role },
        filter: ListFilter::All,
        query: String::new(),
        after: None,
        limit: 50,
    };
    let page = services.messages_list(request).await.unwrap();
    page.messages.into_iter().find(|message| message.subject == subject)
}

async fn wait(services: &Services, role: MailboxRole, subject: &str) -> MessageSummary {
    for attempt in 0..120 {
        if let Some(found) = find(services, role, subject).await {
            return found;
        }
        if attempt % 10 == 0 {
            services.engine().sync_now(None);
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    panic!("the message did not arrive within two minutes");
}

/// Waits until the server has carried out every change.
async fn settled(services: &Services) {
    for _ in 0..60 {
        let pending = services.storage_report().await.unwrap().pending;
        if pending.is_empty() {
            return;
        }
        if let Some(refused) = pending.iter().find(|change| change.error.is_some()) {
            panic!("the server refused a change: {refused:?}");
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    panic!("the server did not carry out the changes in time");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "needs a real account"]
async fn a_real_account_works() {
    let email = env::var("VELORA_LIVE_EMAIL").expect("VELORA_LIVE_EMAIL");
    let password = env::var("VELORA_LIVE_PASSWORD").expect("VELORA_LIVE_PASSWORD");
    let protocol = match env::var("VELORA_LIVE_PROTOCOL").as_deref() {
        Ok("jmap") => Protocol::Jmap,
        _ => Protocol::Imap,
    };
    let dir = tempfile::tempdir().unwrap();
    let db = Database::open(&dir.path().join("velora.sqlite3")).await.unwrap();
    let tls = Tls::new().unwrap();
    let vault = Vault::new(Arc::new(MemoryStore::default()), tls.clone(), OAuthClients::default());
    let services = Services::new(db, FileStore::new(dir.path().join("files")), vault, tls);
    services.engine().start().await.unwrap();

    let suggestion = services.account_suggest(&email, None, Some(protocol)).await.unwrap();
    assert!(suggestion.found, "the provider's settings were not found");
    println!(
        "provider: {:?}, incoming: {}",
        suggestion.config.provider, suggestion.config.incoming.host
    );
    let config = AccountConfig { sync_days: 1, auth: AuthMethod::Password, ..suggestion.config };
    let account = services
        .account_add(config, SignInProof::Password { password }, None, "VELORA test")
        .await
        .unwrap()
        .account
        .id;
    println!("signed in; {} mailboxes", services.mailboxes().await.unwrap().len());

    let subject = format!("VELORA live test {}", MessageId::new());
    let draft = services.draft_create(ComposeKind::New, None, Some(&account), "").await.unwrap();
    let mut content = draft.content.clone();
    content.to = vec![Address::new("", &email)];
    content.subject.clone_from(&subject);
    content.html = "<p>Grüße, <b>VELORA</b></p>".into();
    services.draft_save(&draft.id, content).await.unwrap();
    services.draft_send(&draft.id, None).await.unwrap();

    let received = wait(&services, MailboxRole::Inbox, &subject).await;
    services.message_fetch(&received.id).await.unwrap();
    let opened = services.message_open(&received.id).await.unwrap().detail;
    assert!(opened.text.contains("Grüße, VELORA"), "{}", opened.text);
    println!("sent and received");
    let sent = wait(&services, MailboxRole::Sent, &subject).await;
    tokio::time::sleep(Duration::from_secs(5)).await;
    println!("a copy is in Sent");

    let ids = [received.id.clone()];
    services.messages_act(&ids, &MessageAction::Star { on: true }, None).await.unwrap();
    services.messages_act(&ids, &MessageAction::Trash, None).await.unwrap();
    settled(&services).await;
    assert!(find(&services, MailboxRole::Inbox, &subject).await.is_none());
    println!("starred and moved to the trash");

    services
        .messages_act(&[received.id, sent.id], &MessageAction::DeleteForever, None)
        .await
        .unwrap();
    settled(&services).await;
    println!("deleted again");
}
