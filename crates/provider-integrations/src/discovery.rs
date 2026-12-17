use std::time::Duration;

use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    net::TcpStream,
    time::timeout,
};
use velora_domain::{
    Address, Endpoint, OutgoingSignIn, Protocol, Provider, Security, ValidationError,
};
use velora_protocol_core::Tls;

const LOOKUP_TIMEOUT: Duration = Duration::from_secs(10);
/// More than any real configuration file.
const MAX_FILE: usize = 256 * 1024;

/// Settings found for an address. The sign-in still has to be checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovered {
    pub provider: Provider,
    pub protocol: Protocol,
    pub incoming: Endpoint,
    pub outgoing: Option<Endpoint>,
    pub outgoing_sign_in: OutgoingSignIn,
    pub username: String,
}

/// Looks for the servers of an address that is not at a known provider: first the domain's own
/// configuration file, then Thunderbird's public directory, and last the usual server names.
///
/// Only the domain leaves this computer, never the address.
pub async fn discover(
    tls: &Tls,
    email: &str,
    protocol: Protocol,
) -> Result<Option<Discovered>, ValidationError> {
    Address::new("", email).validate()?;
    if protocol == Protocol::Jmap {
        return Ok(None);
    }
    let domain = email.rsplit_once('@').map_or("", |(_, domain)| domain).to_lowercase();
    let files = [
        format!("https://autoconfig.{domain}/mail/config-v1.1.xml"),
        format!("https://{domain}/.well-known/autoconfig/mail/config-v1.1.xml"),
        format!("https://autoconfig.thunderbird.net/v1.1/{domain}"),
    ];
    // All at once, but the earlier source wins.
    let found = futures::future::join_all(files.iter().map(|url| fetch(tls, url))).await;
    if let Some(found) = found.iter().flatten().find_map(|xml| parse(xml, email, protocol)) {
        return Ok(Some(found));
    }
    Ok(guess(tls, &domain, email, protocol).await)
}

async fn fetch(tls: &Tls, url: &str) -> Option<String> {
    let load = async {
        let mut response = tls.http().ok()?.get(url).send().await.ok()?.error_for_status().ok()?;
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.ok()? {
            body.extend_from_slice(&chunk);
            if body.len() > MAX_FILE {
                return None;
            }
        }
        String::from_utf8(body).ok()
    };
    timeout(LOOKUP_TIMEOUT, load).await.ok().flatten()
}

/// Reads a Thunderbird configuration file. Unencrypted servers are skipped.
fn parse(xml: &str, email: &str, protocol: Protocol) -> Option<Discovered> {
    let document = roxmltree::Document::parse(xml).ok()?;
    let (local, domain) = email.rsplit_once('@')?;
    let fill = |text: &str| {
        text.replace("%EMAILADDRESS%", email)
            .replace("%EMAILLOCALPART%", local)
            .replace("%EMAILDOMAIN%", domain)
    };
    let servers = |tag: &'static str, kind: &'static str| {
        document.descendants().filter(move |node| {
            node.has_tag_name(tag)
                && node.attribute("type").is_some_and(|t| t.eq_ignore_ascii_case(kind))
        })
    };
    let text = |node: roxmltree::Node<'_, '_>, name: &str| {
        let child = node.children().find(|child| child.has_tag_name(name))?;
        Some(fill(child.text()?.trim()))
    };
    let read = |node: roxmltree::Node<'_, '_>| {
        let security = match text(node, "socketType")?.to_uppercase().as_str() {
            "SSL" => Security::Tls,
            "STARTTLS" => Security::StartTls,
            _ => return None,
        };
        let (host, port) = (text(node, "hostname")?, text(node, "port")?.parse().ok()?);
        let endpoint = Endpoint::new(host, port, security);
        endpoint.validate().ok()?;
        Some((endpoint, text(node, "username"), text(node, "authentication")))
    };
    let (incoming, username, _) = servers("incomingServer", protocol.as_str()).find_map(read)?;
    let (outgoing, _, sign_in) = servers("outgoingServer", "smtp").find_map(read)?;
    let sign_in = sign_in.unwrap_or_default().to_lowercase();
    Some(Discovered {
        provider: Provider::Custom,
        protocol,
        incoming,
        outgoing: Some(outgoing),
        outgoing_sign_in: if ["none", "client-ip-address"].contains(&sign_in.as_str()) {
            OutgoingSignIn::None
        } else {
            OutgoingSignIn::Same
        },
        username: username.unwrap_or_else(|| email.to_owned()),
    })
}

/// Whether a server offers mail with a valid certificate. Nobody signs in.
async fn answers(tls: &Tls, endpoint: &Endpoint, protocol: &str) -> bool {
    let attempt = async {
        if endpoint.security == Security::Tls {
            return tls.connect(endpoint).await.ok().map(drop);
        }
        let mut stream = BufReader::new(tls.tcp(endpoint).await.ok()?);
        let (hello, start, ready) = match protocol {
            "imap" => (None, "a STARTTLS", "a OK"),
            "pop3" => (None, "STLS", "+OK"),
            _ => (Some("EHLO [127.0.0.1]"), "STARTTLS", "220"),
        };
        // SMTP answers in several lines, and all but the last have a dash.
        while line(&mut stream).await?.get(3..4) == Some("-") {}
        let mut answer = String::new();
        for command in hello.into_iter().chain([start]) {
            stream.get_mut().write_all(format!("{command}\r\n").as_bytes()).await.ok()?;
            answer = line(&mut stream).await?;
            while answer.get(3..4) == Some("-") {
                answer = line(&mut stream).await?;
            }
        }
        if !answer.starts_with(ready) {
            return None;
        }
        tls.upgrade(&endpoint.host, stream.into_inner()).await.ok().map(drop)
    };
    timeout(LOOKUP_TIMEOUT, attempt).await.ok().flatten().is_some()
}

async fn line(stream: &mut BufReader<TcpStream>) -> Option<String> {
    let mut line = String::new();
    (stream.read_line(&mut line).await.ok()? > 0).then_some(line)
}

/// Tries the usual names and ports: first encrypted from the start, then the older STARTTLS.
async fn guess(tls: &Tls, domain: &str, email: &str, protocol: Protocol) -> Option<Discovered> {
    let first = |kind: &'static str, names: [&str; 2], implicit: u16, upgraded: u16| {
        let hosts =
            [format!("{}.{domain}", names[0]), format!("{}.{domain}", names[1]), domain.to_owned()];
        let candidates: Vec<Endpoint> = [(implicit, Security::Tls), (upgraded, Security::StartTls)]
            .into_iter()
            .flat_map(|(port, security)| {
                hosts
                    .iter()
                    .map(move |host| Endpoint::new(host.clone(), port, security))
                    .collect::<Vec<_>>()
            })
            .collect();
        async move {
            let attempts = candidates.into_iter().map(|endpoint| async move {
                answers(tls, &endpoint, kind).await.then_some(endpoint)
            });
            futures::future::join_all(attempts).await.into_iter().flatten().next()
        }
    };
    let (incoming, outgoing) = match protocol {
        Protocol::Pop3 => tokio::join!(
            first("pop3", ["pop", "mail"], 995, 110),
            first("smtp", ["smtp", "mail"], 465, 587)
        ),
        _ => tokio::join!(
            first("imap", ["imap", "mail"], 993, 143),
            first("smtp", ["smtp", "mail"], 465, 587)
        ),
    };
    let incoming = incoming?;
    let outgoing = outgoing
        .unwrap_or_else(|| Endpoint::new(format!("smtp.{domain}"), 587, Security::StartTls));
    Some(Discovered {
        provider: Provider::Custom,
        protocol,
        incoming,
        outgoing: Some(outgoing),
        outgoing_sign_in: OutgoingSignIn::Same,
        username: email.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use velora_test_servers::TestServer;

    use super::*;

    const FILE: &str = r#"<?xml version="1.0"?>
        <clientConfig version="1.1"><emailProvider id="example.com">
          <incomingServer type="pop3"><hostname>pop.example.com</hostname><port>995</port>
            <socketType>SSL</socketType><username>%EMAILADDRESS%</username></incomingServer>
          <incomingServer type="imap"><hostname>plain.example.com</hostname><port>143</port>
            <socketType>plain</socketType><username>%EMAILADDRESS%</username></incomingServer>
          <incomingServer type="imap"><hostname>mail.%EMAILDOMAIN%</hostname><port>993</port>
            <socketType>SSL</socketType><username>%EMAILLOCALPART%</username></incomingServer>
          <outgoingServer type="smtp"><hostname>mail.example.com</hostname><port>587</port>
            <socketType>STARTTLS</socketType><username>%EMAILADDRESS%</username>
            <authentication>password-cleartext</authentication></outgoingServer>
        </emailProvider></clientConfig>"#;

    #[test]
    fn reads_configuration_files_and_skips_unencrypted_servers() {
        let email = "ann@example.com";
        let found = parse(FILE, email, Protocol::Imap).unwrap();
        assert_eq!(found.incoming, Endpoint::new("mail.example.com", 993, Security::Tls));
        assert_eq!(
            found.outgoing,
            Some(Endpoint::new("mail.example.com", 587, Security::StartTls))
        );
        assert_eq!(
            (found.username.as_str(), found.outgoing_sign_in),
            ("ann", OutgoingSignIn::Same)
        );
        let pop3 = parse(FILE, email, Protocol::Pop3).unwrap();
        assert_eq!(pop3.incoming, Endpoint::new("pop.example.com", 995, Security::Tls));
        let relay = FILE.replace("password-cleartext", "client-IP-address");
        assert_eq!(
            parse(&relay, email, Protocol::Imap).unwrap().outgoing_sign_in,
            OutgoingSignIn::None
        );
        assert_eq!(parse("<html>", email, Protocol::Imap), None);
        assert_eq!(parse(&FILE.replace("%EMAILDOMAIN%", "x/../y"), email, Protocol::Imap), None);
    }

    #[tokio::test]
    async fn recognises_old_and_new_servers_by_their_answer() {
        let server = TestServer::start().await;
        let tls = Tls::with_extra_roots(vec![server.root()]).unwrap();
        for (protocol, implicit, upgraded) in [
            ("imap", server.imap, server.imap_starttls),
            ("pop3", server.pop3, server.pop3_starttls),
            ("smtp", server.smtp, server.smtp_starttls),
        ] {
            for (port, security) in [(implicit, Security::Tls), (upgraded, Security::StartTls)] {
                let endpoint = Endpoint::new("localhost", port, security);
                assert!(answers(&tls, &endpoint, protocol).await, "{protocol} {security:?}");
                // A certificate that nobody vouches for does not count.
                assert!(!answers(&Tls::new().unwrap(), &endpoint, protocol).await);
            }
        }
        server.store().plain = true;
        let endpoint = Endpoint::new("localhost", server.smtp_starttls, Security::StartTls);
        assert!(!answers(&tls, &endpoint, "smtp").await, "a server without encryption");
    }

    /// `cargo test -p velora-provider-integrations -- --ignored` asks the real directory.
    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn finds_real_providers() {
        let tls = Tls::new().unwrap();
        for domain in ["icloud.com", "aol.com", "gmx.net", "web.de", "zoho.com", "posteo.de"] {
            for protocol in [Protocol::Imap, Protocol::Pop3] {
                let found = discover(&tls, &format!("someone@{domain}"), protocol).await.unwrap();
                let Some(found) = found else {
                    assert_eq!((domain, protocol), ("icloud.com", Protocol::Pop3));
                    continue;
                };
                assert_ne!(found.incoming.security, Security::None);
                assert!(answers(&tls, &found.incoming, protocol.as_str()).await, "{found:?}");
                assert!(answers(&tls, &found.outgoing.unwrap(), "smtp").await, "{domain}");
            }
        }
    }

    #[tokio::test]
    #[ignore = "needs the internet"]
    async fn built_in_settings_reach_their_providers() {
        let tls = Tls::new().unwrap();
        for &provider in velora_domain::Provider::ALL {
            for protocol in [Protocol::Imap, Protocol::Pop3] {
                let Some(preset) = crate::preset(provider, protocol) else { continue };
                assert!(answers(&tls, &preset.incoming, protocol.as_str()).await, "{preset:?}");
                assert!(answers(&tls, &preset.outgoing.unwrap(), "smtp").await, "{provider:?}");
            }
        }
    }
}
