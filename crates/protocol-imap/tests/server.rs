//! Runs the adapter against a real TLS server on this computer.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::{collections::HashSet, time::Duration};

use tokio::sync::Notify;
use velora_domain::{Endpoint, MailboxRole, Security};
use velora_protocol_core::{Credentials, MailError, MailSession, Secret, ServerFlag, Tls};
use velora_protocol_imap::ImapSession;
use velora_test_servers::{PASSWORD, TOKEN, TestServer, USER, mail};

fn password(text: &str) -> Credentials {
    Credentials::Password { username: USER.into(), password: Secret::new(text.into()) }
}

async fn session(server: &TestServer) -> ImapSession {
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    let endpoint = Endpoint::new("localhost", server.imap, Security::Tls);
    ImapSession::connect(&tls, &endpoint, &password(PASSWORD)).await.unwrap()
}

fn set(uids: &[&str]) -> HashSet<String> {
    uids.iter().map(|&uid| uid.to_owned()).collect()
}

#[tokio::test]
async fn refuses_servers_it_cannot_verify() {
    let server = TestServer::start().await;
    let untrusted = Tls::new().unwrap();
    let endpoint = Endpoint::new("localhost", server.imap, Security::Tls);
    let error =
        ImapSession::connect(&untrusted, &endpoint, &password(PASSWORD)).await.err().unwrap();
    assert!(matches!(error, MailError::Certificate(_)), "{error:?}");

    // The right authority, but a certificate for another name.
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    let endpoint = Endpoint::new("127.0.0.1", server.imap, Security::Tls);
    let error = ImapSession::connect(&tls, &endpoint, &password(PASSWORD)).await.err().unwrap();
    assert!(matches!(error, MailError::Certificate(_)), "{error:?}");
    assert!(server.store().log.is_empty());
}

#[tokio::test]
async fn signs_in_with_password_token_and_starttls() {
    let server = TestServer::start().await;
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    let implicit = Endpoint::new("localhost", server.imap, Security::Tls);
    let starttls = Endpoint::new("localhost", server.imap_starttls, Security::StartTls);
    let token = |text: &str| Credentials::OAuth {
        username: USER.into(),
        access_token: Secret::new(text.into()),
    };

    let error = ImapSession::connect(&tls, &implicit, &password("wrong")).await.err().unwrap();
    assert_eq!(error, MailError::Auth("wrong user name or password".into()));
    let error = ImapSession::connect(&tls, &implicit, &token("old")).await.err().unwrap();
    assert!(matches!(error, MailError::Auth(_)), "{error:?}");
    ImapSession::connect(&tls, &implicit, &token(TOKEN)).await.unwrap().close().await;

    let session = ImapSession::connect(&tls, &starttls, &password(PASSWORD)).await.unwrap();
    assert!(!session.capabilities().contains(&"EVIL".to_owned()));
    assert!(session.capabilities().contains(&"IDLE".to_owned()));

    // Passwords that LOGIN cannot carry go through AUTHENTICATE PLAIN.
    server.store().password = "pässwörd".into();
    ImapSession::connect(&tls, &implicit, &password("pässwörd")).await.unwrap();
}

#[tokio::test]
async fn lists_mailboxes_with_roles_and_readable_names() {
    let server = TestServer::start().await;
    let mailboxes = session(&server).await.mailboxes().await.unwrap();
    let find = |role| mailboxes.iter().find(|m| m.role == Some(role)).unwrap();
    assert_eq!(find(MailboxRole::Inbox).path, "Inbox");
    assert_eq!(find(MailboxRole::Trash).remote_id, "Trash");
    let cafe = mailboxes.iter().find(|m| m.path == "Projects/Café").unwrap();
    assert_eq!((cafe.remote_id.as_str(), cafe.role), ("Projects/Caf&AOk-", None));
}

#[tokio::test]
async fn reports_only_what_changed() {
    let server = TestServer::start().await;
    for n in 1..=3 {
        server.deliver("INBOX", &mail("Bob <bob@x.example>", &format!("Message {n}"), "Hello"));
    }
    let mut session = session(&server).await;
    let first = session.changes("INBOX", None, &HashSet::new()).await.unwrap();
    assert_eq!(first.new, ["3", "2", "1"]);

    let envelopes = session.envelopes("INBOX", &first.new).await.unwrap();
    assert_eq!(envelopes[0].subject, "Message 3");
    assert_eq!(envelopes[0].from.email, "bob@x.example");
    assert_eq!(envelopes[0].message_id.as_deref(), Some("message-3@test"));
    let raw = session.raw("INBOX", "2").await.unwrap().unwrap();
    assert!(String::from_utf8(raw).unwrap().ends_with("Hello\r\n"));
    assert_eq!(session.raw("INBOX", "99").await.unwrap(), None);

    // Nothing changed: no search, no fetch.
    server.store().log.clear();
    let known = set(&["1", "2", "3"]);
    let same = session.changes("INBOX", Some(&first.state), &known).await.unwrap();
    assert_eq!((same.new.len(), same.gone.len(), same.flags.len()), (0, 0, 0));
    assert_eq!(server.store().log.len(), 1);

    server.store().set_flag("INBOX", 2, "\\Seen", true);
    server.store().remove("INBOX", 1);
    server.deliver("INBOX", &mail("b@x.example", "Message 4", ""));
    let next = session.changes("INBOX", Some(&first.state), &known).await.unwrap();
    assert_eq!((next.new, next.gone), (vec!["4".to_owned()], vec!["1".to_owned()]));
    assert_eq!(next.flags.len(), 1, "only the changed message is read again");
    assert!(next.flags[0].0 == "2" && next.flags[0].1.read);

    // The mailbox was recreated on the server.
    server.store().folder("INBOX").unwrap().validity = 999;
    let reset = session.changes("INBOX", Some(&next.state), &known).await.unwrap();
    assert!(reset.reset);
    assert_eq!(reset.new.len(), 3);
}

#[tokio::test]
async fn works_without_any_extension() {
    let server = TestServer::start().await;
    server.store().capabilities = vec!["IMAP4rev1"];
    for n in 1..=3 {
        server.deliver("INBOX", &mail("b@x.example", &format!("Message {n}"), ""));
    }
    let mut session = session(&server).await;
    let first = session.changes("INBOX", None, &HashSet::new()).await.unwrap();
    let known = set(&["1", "2", "3"]);
    server.store().set_flag("INBOX", 3, "\\Flagged", true);
    let next = session.changes("INBOX", Some(&first.state), &known).await.unwrap();
    assert!(next.flags.iter().any(|(uid, flags)| uid == "3" && flags.starred));

    // MOVE is replaced by COPY and deletion. Messages marked by others are not expunged.
    let moved = session.move_to("INBOX", &["1".into()], "Archive").await.unwrap();
    assert!(moved.is_empty(), "the server did not say where it went");
    assert_eq!(server.store().messages("Archive").len(), 1);
    assert!(!server.store().log.iter().any(|line| line.contains("EXPUNGE")));
    let after = session.changes("INBOX", Some(&next.state), &known).await.unwrap();
    assert_eq!(after.gone, ["1"]);
}

#[tokio::test]
async fn carries_out_operations() {
    let server = TestServer::start().await;
    for n in 1..=4 {
        server.deliver("INBOX", &mail("b@x.example", &format!("Message {n}"), ""));
    }
    let mut session = session(&server).await;
    let uids = |list: &[&str]| list.iter().map(|&uid| uid.to_owned()).collect::<Vec<_>>();
    session.set_flag("INBOX", &uids(&["1", "2", "4"]), &ServerFlag::Read, true).await.unwrap();
    session
        .set_flag("INBOX", &uids(&["1"]), &ServerFlag::Keyword("follow_up".into()), true)
        .await
        .unwrap();
    session.set_flag("INBOX", &uids(&["2"]), &ServerFlag::Read, false).await.unwrap();
    assert!(server.store().log.contains(&"UID STORE 1:2,4 +FLAGS.SILENT (\\Seen)".to_owned()));
    assert_eq!(server.store().messages("INBOX")[0].flags, ["\\Seen", "follow_up"]);
    assert!(server.store().messages("INBOX")[1].flags.is_empty());

    let moved = session.move_to("INBOX", &uids(&["1", "3"]), "Archive").await.unwrap();
    assert_eq!((moved["1"].as_str(), moved["3"].as_str()), ("1", "2"));
    session.delete("INBOX", &uids(&["2"])).await.unwrap();
    assert_eq!(server.store().messages("INBOX").len(), 1);

    let uid = session.append("Sent", b"Subject: \xc3\xa4\r\n\r\nx\r\n").await.unwrap();
    assert_eq!(uid.as_deref(), Some("1"));
    assert_eq!(server.store().messages("Sent")[0].flags, ["\\Seen"]);
    assert!(matches!(session.append("Nope", b"x").await, Err(MailError::Refused(_))));

    session.create_mailbox("Projects/Übung").await.unwrap();
    assert!(session.create_mailbox("Projects/Übung").await.is_err());
    let name = session.rename_mailbox("Projects/&ANw-bung", "Projects/New \"x\"").await.unwrap();
    assert_eq!(name, "Projects/New \"x\"");
    session.delete_mailbox(&name).await.unwrap();
    assert!(!session.mailboxes().await.unwrap().iter().any(|m| m.path.contains("New")));
    assert!(session.create_mailbox("a\r\nDELETE INBOX").await.is_err());
}

#[tokio::test]
async fn idle_wakes_on_mail_on_request_and_on_time() {
    let server = TestServer::start().await;
    let mut session = session(&server).await;
    let stop = Notify::new();
    let long = Duration::from_secs(20);
    let deliver = async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        server.deliver("INBOX", &mail("b@x.example", "News", ""));
    };
    let (changed, ()) = tokio::join!(session.wait("INBOX", long, &stop), deliver);
    assert!(changed.unwrap());
    stop.notify_one();
    assert!(!session.wait("INBOX", long, &stop).await.unwrap());
    assert!(!session.wait("INBOX", Duration::from_millis(50), &stop).await.unwrap());
    // The session is still usable afterwards.
    assert_eq!(session.changes("INBOX", None, &HashSet::new()).await.unwrap().new.len(), 1);
}

#[tokio::test]
async fn a_lost_connection_is_temporary() {
    let server = TestServer::start().await;
    let mut session = session(&server).await;
    server.break_at("before LIST");
    let error = session.mailboxes().await.unwrap_err();
    assert!(error.is_temporary(), "{error:?}");
}
