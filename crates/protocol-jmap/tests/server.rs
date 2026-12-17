//! Runs the adapter against a real TLS server on this computer.
#![allow(clippy::unwrap_used)]

use std::{collections::HashSet, time::Duration};

use tokio::sync::Notify;
use velora_domain::{Endpoint, MailboxRole, Security};
use velora_protocol_core::{
    Credentials, MailError, MailSession, Secret, SendError, ServerFlag, Tls,
};
use velora_protocol_jmap::JmapSession;
use velora_test_servers::{PASSWORD, TOKEN, TestServer, USER, mail};

fn password(text: &str) -> Credentials {
    Credentials::Password { username: USER.into(), password: Secret::new(text.into()) }
}

async fn session(server: &TestServer) -> JmapSession {
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    JmapSession::connect(&tls, &endpoint(server), &password(PASSWORD)).await.unwrap()
}

fn endpoint(server: &TestServer) -> Endpoint {
    Endpoint::new("localhost", server.jmap, Security::Tls)
}

#[tokio::test]
async fn signs_in_and_reports_problems() {
    let server = TestServer::start().await;
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    let error =
        JmapSession::connect(&tls, &endpoint(&server), &password("wrong")).await.err().unwrap();
    assert!(matches!(error, MailError::Auth(_)), "{error:?}");
    let error = JmapSession::connect(&Tls::new().unwrap(), &endpoint(&server), &password(PASSWORD))
        .await
        .err()
        .unwrap();
    assert!(matches!(error, MailError::Certificate(_)), "{error:?}");
    let token =
        Credentials::OAuth { username: USER.into(), access_token: Secret::new(TOKEN.into()) };
    let mut session = JmapSession::connect(&tls, &endpoint(&server), &token).await.unwrap();
    let mailboxes = session.mailboxes().await.unwrap();
    assert!(mailboxes.iter().any(|m| m.role == Some(MailboxRole::Inbox) && m.path == "Inbox"));
}

#[tokio::test]
async fn reports_only_what_changed() {
    let server = TestServer::start().await;
    for n in 1..=5 {
        server.deliver("INBOX", &mail("Bob <bob@x.example>", &format!("Message {n}"), "Hello"));
    }
    let mut session = session(&server).await;
    let first = session.changes("INBOX", None, &HashSet::new()).await.unwrap();
    assert_eq!(first.new.len(), 5);
    // More than the server returns at once.
    let envelopes = session.envelopes("INBOX", &first.new).await.unwrap();
    assert_eq!(envelopes.len(), 5);
    assert_eq!(envelopes[0].subject, "Message 5");
    assert_eq!(envelopes[0].from.name, "Bob");
    let raw = session.raw("INBOX", &first.new[0]).await.unwrap().unwrap();
    assert!(String::from_utf8(raw).unwrap().contains("Message 5"));

    let known: HashSet<String> = first.new.iter().cloned().collect();
    server.store().set_flag("INBOX", 2, "\\Seen", true);
    server.store().transfer("INBOX", 1, "Archive", false);
    server.store().remove("INBOX", 3);
    server.deliver("INBOX", &mail("b@x.example", "Message 6", ""));
    session.mailboxes().await.unwrap();
    server.store().log.clear();
    let inbox = session.changes("INBOX", Some(&first.state), &known).await.unwrap();
    let archive = session.changes("Archive", Some(&first.state), &HashSet::new()).await.unwrap();
    assert_eq!((inbox.new.len(), inbox.gone.len(), inbox.flags.len()), (1, 2, 1));
    assert_eq!(archive.new.len(), 1);
    let asked = server.store().log.iter().filter(|line| *line == "Email/changes").count();
    assert_eq!(asked, 1, "one question answers all mailboxes");

    // The server has forgotten what happened since, so everything is compared.
    session.mailboxes().await.unwrap();
    server.store().oldest_state = 1_000;
    let full = session.changes("INBOX", Some(&first.state), &known).await.unwrap();
    assert_eq!((full.new.len(), full.gone.len(), full.flags.len()), (1, 2, 3));
}

#[tokio::test]
async fn carries_out_operations() {
    let server = TestServer::start().await;
    server.deliver("INBOX", &mail("b@x.example", "One", ""));
    let mut session = session(&server).await;
    let id = server.store().messages("INBOX")[0].id.clone();
    let one = [id.clone()];
    session.set_flag("INBOX", &one, &ServerFlag::Read, true).await.unwrap();
    session.set_flag("INBOX", &one, &ServerFlag::Keyword("follow_up".into()), true).await.unwrap();
    assert_eq!(server.store().messages("INBOX")[0].flags, ["\\Seen", "follow_up"]);
    let moved = session.move_to("INBOX", &one, "Archive").await.unwrap();
    assert_eq!(moved[&id], id);
    assert_eq!(server.store().messages("Archive").len(), 1);
    session.delete("Archive", &one).await.unwrap();
    session.delete("Archive", &one).await.unwrap();
    assert!(server.store().messages("Archive").is_empty());
    assert!(session.append("Sent", b"Subject: x\r\n\r\n").await.unwrap().is_some());
    assert_eq!(server.store().messages("Sent")[0].flags, ["\\Seen"]);
}

#[tokio::test]
async fn sends_and_files_the_copy() {
    let server = TestServer::start().await;
    let mut session = session(&server).await;
    let raw = mail(USER, "Out", "Hi");
    let to = ["a@x.example".to_owned()];
    session.send(USER, &to, raw.as_bytes()).await.unwrap();
    assert_eq!(server.store().sent.len(), 1);
    assert_eq!(server.store().sent[0].raw, raw);
    assert_eq!(server.store().messages("Sent")[0].flags, ["\\Seen"]);
    assert!(server.store().messages("Drafts").is_empty());

    let error = session.send("other@x.example", &to, raw.as_bytes()).await.unwrap_err();
    assert!(matches!(error, SendError::NotSent(MailError::Refused(_))), "{error:?}");
    server.store().rejected = vec!["a@x.example".into()];
    let error = session.send(USER, &to, raw.as_bytes()).await.unwrap_err();
    assert!(matches!(error, SendError::NotSent(MailError::Refused(_))), "{error:?}");
    assert!(server.store().messages("Drafts").is_empty(), "nothing is left behind");

    server.store().rejected.clear();
    server.break_at("after EmailSubmission/set");
    assert_eq!(session.send(USER, &to, raw.as_bytes()).await.unwrap_err(), SendError::Uncertain);
    assert_eq!(server.store().sent.len(), 2);
}

#[tokio::test]
async fn push_wakes_the_client() {
    let server = TestServer::start().await;
    let mut session = session(&server).await;
    let stop = Notify::new();
    let deliver = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        server.deliver("INBOX", &mail("b@x.example", "News", ""));
    };
    let (changed, ()) =
        tokio::join!(session.wait("INBOX", Duration::from_secs(20), &stop), deliver);
    assert!(changed.unwrap());
    stop.notify_one();
    assert!(!session.wait("INBOX", Duration::from_secs(20), &stop).await.unwrap());
}
