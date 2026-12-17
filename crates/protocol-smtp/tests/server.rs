//! Runs the adapter against a real TLS server on this computer.
#![allow(clippy::unwrap_used)]

use velora_domain::{Endpoint, Security};
use velora_protocol_core::{Credentials, MailError, Secret, SendError, Tls};
use velora_protocol_smtp::SmtpSession;
use velora_test_servers::{PASSWORD, TOKEN, TestServer, USER, mail};

fn password(text: &str) -> Credentials {
    Credentials::Password { username: USER.into(), password: Secret::new(text.into()) }
}

async fn connect(server: &TestServer) -> SmtpSession {
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    let endpoint = Endpoint::new("localhost", server.smtp, Security::Tls);
    SmtpSession::connect(&tls, &endpoint, Some(&password(PASSWORD))).await.unwrap()
}

fn to(list: &[&str]) -> Vec<String> {
    list.iter().map(|&one| one.to_owned()).collect()
}

#[tokio::test]
async fn sends_over_both_kinds_of_encryption() {
    let server = TestServer::start().await;
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    let raw = mail(USER, "Hi", "Grüße\r\n.hidden\r\n..two\r\n.");
    for (port, security) in
        [(server.smtp, Security::Tls), (server.smtp_starttls, Security::StartTls)]
    {
        let endpoint = Endpoint::new("localhost", port, security);
        let mut session =
            SmtpSession::connect(&tls, &endpoint, Some(&password(PASSWORD))).await.unwrap();
        session.send(USER, &to(&["a@x.example", "ü@x.example"]), raw.as_bytes()).await.unwrap();
        session.close().await;
    }
    let store = server.store();
    assert_eq!(store.sent.len(), 2);
    assert_eq!(store.sent[1].to, ["a@x.example", "ü@x.example"]);
    assert_eq!(store.sent[1].raw, raw);
    // The computer's name is not given away.
    assert!(store.log.contains(&"EHLO [127.0.0.1]".to_owned()), "{:?}", store.log);
}

#[tokio::test]
async fn reports_sign_in_and_certificate_problems() {
    let server = TestServer::start().await;
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    let endpoint = Endpoint::new("localhost", server.smtp, Security::Tls);
    let error =
        SmtpSession::connect(&tls, &endpoint, Some(&password("wrong"))).await.err().unwrap();
    assert!(matches!(error, MailError::Auth(_)), "{error:?}");
    let error = SmtpSession::connect(&Tls::new().unwrap(), &endpoint, Some(&password(PASSWORD)))
        .await
        .err()
        .unwrap();
    assert!(matches!(error, MailError::Certificate(_)), "{error:?}");
    let token =
        Credentials::OAuth { username: USER.into(), access_token: Secret::new(TOKEN.into()) };
    SmtpSession::connect(&tls, &endpoint, Some(&token)).await.unwrap();
}

#[tokio::test]
async fn one_refused_recipient_stops_the_message() {
    let server = TestServer::start().await;
    server.store().rejected = to(&["nobody@x.example"]);
    let mut session = connect(&server).await;
    let error =
        session.send(USER, &to(&["a@x.example", "nobody@x.example"]), b"x\r\n").await.unwrap_err();
    assert!(
        matches!(&error, SendError::NotSent(MailError::Refused(text)) if text.contains("nobody@x.example")),
        "{error:?}"
    );
    assert!(server.store().sent.is_empty());
}

#[tokio::test]
async fn knows_whether_a_lost_connection_is_safe_to_retry() {
    let server = TestServer::start().await;
    server.break_at("smtp DATA");
    let error =
        connect(&server).await.send(USER, &to(&["a@x.example"]), b"x\r\n").await.unwrap_err();
    assert!(matches!(&error, SendError::NotSent(error) if error.is_temporary()), "{error:?}");
    assert!(server.store().sent.is_empty());

    server.break_at("smtp after content");
    let error =
        connect(&server).await.send(USER, &to(&["a@x.example"]), b"x\r\n").await.unwrap_err();
    assert_eq!(error, SendError::Uncertain);
    assert_eq!(server.store().sent.len(), 1, "the server did accept it");
}
