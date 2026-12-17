//! Runs the adapter against a real TLS server on this computer.
#![allow(clippy::unwrap_used)]

use velora_domain::{Endpoint, Security};
use velora_protocol_core::{Credentials, MailError, Secret, Tls};
use velora_protocol_pop3::Pop3Session;
use velora_test_servers::{PASSWORD, TestServer, USER, mail};

fn password(text: &str) -> Credentials {
    Credentials::Password { username: USER.into(), password: Secret::new(text.into()) }
}

#[tokio::test]
async fn downloads_exactly_and_deletes_on_request() {
    let server = TestServer::start().await;
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    let first = mail("b@x.example", "One", ".dot\r\n..dots\r\n.\r\nend");
    server.deliver("INBOX", &first);
    server.deliver("INBOX", &mail("b@x.example", "Two", ""));

    for (port, security) in
        [(server.pop3, Security::Tls), (server.pop3_starttls, Security::StartTls)]
    {
        let endpoint = Endpoint::new("localhost", port, security);
        let mut session = Pop3Session::connect(&tls, &endpoint, &password(PASSWORD)).await.unwrap();
        let list = session.list().await.unwrap();
        assert_eq!(list.len(), 2);
        assert_eq!(session.download(&list[0]).await.unwrap(), first.as_bytes());
        session.close().await.unwrap();
    }
    assert_eq!(server.store().messages("INBOX").len(), 2);

    let endpoint = Endpoint::new("localhost", server.pop3, Security::Tls);
    let mut session = Pop3Session::connect(&tls, &endpoint, &password(PASSWORD)).await.unwrap();
    let list = session.list().await.unwrap();
    session.delete(&list[0]).await.unwrap();
    session.close().await.unwrap();
    assert_eq!(server.store().messages("INBOX").len(), 1);
}

#[tokio::test]
async fn reports_problems() {
    let server = TestServer::start().await;
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    let endpoint = Endpoint::new("localhost", server.pop3, Security::Tls);
    let error = Pop3Session::connect(&tls, &endpoint, &password("wrong")).await.err().unwrap();
    assert!(matches!(error, MailError::Auth(_)), "{error:?}");
    let error = Pop3Session::connect(&Tls::new().unwrap(), &endpoint, &password(PASSWORD))
        .await
        .err()
        .unwrap();
    assert!(matches!(error, MailError::Certificate(_)), "{error:?}");
    let mut session = Pop3Session::connect(&tls, &endpoint, &password(PASSWORD)).await.unwrap();
    server.break_at("pop3 UIDL");
    assert!(session.list().await.unwrap_err().is_temporary());
}
