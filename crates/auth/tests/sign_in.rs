//! Signs in against a real HTTPS token server on this computer, with the test as the browser.
#![allow(clippy::unwrap_used)]

use std::{collections::HashMap, sync::Arc};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};
use url::Url;
use velora_auth::{
    CredentialStore, MemoryStore, OAuthClient, OAuthClients, OAuthError, OAuthFlow, RedirectHost,
    Vault,
};
use velora_domain::{
    Account, AccountConfig, AccountId, AuthMethod, Endpoint, OutgoingSignIn, Protocol, Provider,
    Security,
};
use velora_protocol_core::{Credentials, MailError, Tls};
use velora_test_servers::TestServer;

fn client(server: &TestServer) -> OAuthClient {
    OAuthClient {
        client_id: "velora-test".into(),
        client_secret: None,
        authorize_url: format!("https://localhost:{}/authorize?tenant=x", server.jmap),
        token_url: format!("https://localhost:{}/token", server.jmap),
        scopes: "mail offline_access".into(),
        redirect_host: RedirectHost::Ip,
    }
}

/// Plays the browser: follows the redirect with these parameters.
async fn visit(redirect: &str, query: &str) -> String {
    let url = Url::parse(redirect).unwrap();
    let mut stream = TcpStream::connect(("127.0.0.1", url.port().unwrap())).await.unwrap();
    stream
        .write_all(format!("GET /?{query} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes())
        .await
        .unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer
}

fn parameters(flow: &OAuthFlow) -> HashMap<String, String> {
    Url::parse(&flow.url).unwrap().query_pairs().into_owned().collect()
}

#[tokio::test]
async fn signs_in_renews_and_notices_withdrawal() {
    let server = TestServer::start().await;
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    let flow = OAuthFlow::start(&client(&server), "ann@localhost").await.unwrap();
    let sent = parameters(&flow);
    assert_eq!((sent["code_challenge_method"].as_str(), sent["tenant"].as_str()), ("S256", "x"));
    server.store().challenge = sent["code_challenge"].clone();
    let (redirect, state) = (sent["redirect_uri"].clone(), sent["state"].clone());
    let browser = async {
        assert!(visit(&redirect, "").await.starts_with("HTTP/1.1 404"));
        // An answer made up by someone else is ignored.
        visit(&redirect, "code=evil&state=guess").await;
        assert!(
            visit(&redirect, &format!("code=good-code&state={state}")).await.contains("signed in")
        );
    };
    let (tokens, ()) = tokio::join!(flow.finish(&tls), browser);
    let tokens = tokens.unwrap();
    assert!(!format!("{tokens:?}").contains("token-"));

    let mut clients = OAuthClients::default();
    clients.insert(Provider::Google, client(&server));
    let store = Arc::new(MemoryStore::default());
    let vault = Vault::new(store.clone(), tls, clients);
    let account = Account {
        id: AccountId::new(),
        last_sync_at: None,
        config: AccountConfig {
            name: "A".into(),
            email: "ann@localhost".into(),
            provider: Provider::Google,
            protocol: Protocol::Imap,
            auth: AuthMethod::OAuth,
            username: "ann@localhost".into(),
            incoming: Endpoint::new("localhost", 1, Security::Tls),
            outgoing: None,
            outgoing_sign_in: OutgoingSignIn::Same,
            outgoing_username: String::new(),
            sync_days: 30,
            delete_after_days: None,
        },
    };
    vault.account_signed_in(&account.id, tokens).await.unwrap();
    let token = async || match vault.credentials(&account).await {
        Ok(Credentials::OAuth { access_token, .. }) => Ok(access_token.expose().to_owned()),
        Ok(other) => unreachable!("{other:?}"),
        Err(error) => Err(error),
    };
    assert_eq!(token().await.unwrap(), "token-1");
    assert!(vault.token_rejected(&account.id).await);
    assert_eq!(token().await.unwrap(), "token-1", "renewed");
    assert_eq!(server.store().log.iter().filter(|line| line.contains("refresh_token")).count(), 1);
    // The provider replaced the refresh token.
    let stored = store.get(&format!("account/{}", account.id)).unwrap().unwrap();
    assert_eq!(stored.expose(), "refresh-2");

    server.store().withdrawn = true;
    vault.token_rejected(&account.id).await;
    assert!(matches!(token().await, Err(MailError::Auth(_))));
}

#[tokio::test]
async fn reports_a_refusal() {
    let server = TestServer::start().await;
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    let flow = OAuthFlow::start(&client(&server), "").await.unwrap();
    let sent = parameters(&flow);
    let query = format!("error=access_denied&state={}", sent["state"]);
    let (result, _) = tokio::join!(flow.finish(&tls), visit(&sent["redirect_uri"], &query));
    assert!(matches!(result, Err(OAuthError::Cancelled)));
}

/// Microsoft only matches a registered `http://localhost`, and browsers may take either address.
#[tokio::test]
async fn answers_on_localhost_over_either_address() {
    let server = TestServer::start().await;
    let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
    let local = OAuthClient { redirect_host: RedirectHost::Localhost, ..client(&server) };
    for address in ["127.0.0.1", "::1"] {
        let flow = OAuthFlow::start(&local, "").await.unwrap();
        let sent = parameters(&flow);
        let redirect = Url::parse(&sent["redirect_uri"]).unwrap();
        assert_eq!(redirect.host_str(), Some("localhost"));
        let port = redirect.port().unwrap();
        let Ok(mut stream) = TcpStream::connect((address, port)).await else {
            // No IPv6 on this computer.
            assert_eq!(address, "::1");
            continue;
        };
        let query = format!("error=access_denied&state={}", sent["state"]);
        let browser = async {
            stream
                .write_all(format!("GET /?{query} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes())
                .await
                .unwrap();
            let mut answer = String::new();
            stream.read_to_string(&mut answer).await.unwrap();
        };
        let (result, ()) = tokio::join!(flow.finish(&tls), browser);
        assert!(matches!(result, Err(OAuthError::Cancelled)), "over {address}");
    }
}
