use velora_domain::{AccountConfig, Endpoint, Protocol, Provider, Security};

/// Servers of a well-known provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preset {
    pub incoming: Endpoint,
    pub outgoing: Option<Endpoint>,
    /// Where to create an app password. `None` if the provider only accepts its own sign-in.
    pub app_password_url: Option<&'static str>,
}

pub fn preset(provider: Provider, protocol: Protocol) -> Option<Preset> {
    let tls = |host: &str, port| Endpoint::new(host, port, Security::Tls);
    Some(match (provider, protocol) {
        (Provider::Google, Protocol::Imap) => Preset {
            incoming: tls("imap.gmail.com", 993),
            outgoing: Some(tls("smtp.gmail.com", 465)),
            app_password_url: Some("https://myaccount.google.com/apppasswords"),
        },
        (Provider::Google, Protocol::Pop3) => Preset {
            incoming: tls("pop.gmail.com", 995),
            outgoing: Some(tls("smtp.gmail.com", 465)),
            app_password_url: Some("https://myaccount.google.com/apppasswords"),
        },
        (Provider::Microsoft, Protocol::Imap) => Preset {
            incoming: tls("outlook.office365.com", 993),
            outgoing: Some(Endpoint::new("smtp.office365.com", 587, Security::StartTls)),
            app_password_url: None,
        },
        (Provider::Yahoo, Protocol::Imap) => Preset {
            incoming: tls("imap.mail.yahoo.com", 993),
            outgoing: Some(tls("smtp.mail.yahoo.com", 465)),
            app_password_url: Some("https://login.yahoo.com/account/security"),
        },
        (Provider::Yahoo, Protocol::Pop3) => Preset {
            incoming: tls("pop.mail.yahoo.com", 995),
            outgoing: Some(tls("smtp.mail.yahoo.com", 465)),
            app_password_url: Some("https://login.yahoo.com/account/security"),
        },
        (Provider::Fastmail, Protocol::Pop3) => Preset {
            incoming: tls("pop.fastmail.com", 995),
            outgoing: Some(tls("smtp.fastmail.com", 465)),
            app_password_url: Some("https://app.fastmail.com/settings/security/apps"),
        },
        (Provider::Fastmail, Protocol::Imap) => Preset {
            incoming: tls("imap.fastmail.com", 993),
            outgoing: Some(tls("smtp.fastmail.com", 465)),
            app_password_url: Some("https://app.fastmail.com/settings/security/apps"),
        },
        (Provider::Fastmail, Protocol::Jmap) => Preset {
            incoming: tls("api.fastmail.com", 443),
            outgoing: None,
            app_password_url: Some("https://app.fastmail.com/settings/security/tokens"),
        },
        _ => return None,
    })
}

/// Recognises a provider by the domain of an address.
pub fn provider_of(email: &str) -> Option<Provider> {
    let domain = email.rsplit_once('@')?.1.to_lowercase();
    let yahoo = domain.strip_prefix("yahoo.").is_some_and(|rest| rest.len() <= 6);
    Some(match domain.as_str() {
        "gmail.com" | "googlemail.com" => Provider::Google,
        "outlook.com" | "hotmail.com" | "live.com" | "msn.com" => Provider::Microsoft,
        "ymail.com" | "rocketmail.com" => Provider::Yahoo,
        "fastmail.com" | "fastmail.fm" => Provider::Fastmail,
        _ if yahoo => Provider::Yahoo,
        _ => return None,
    })
}

/// Whether the server stores a copy of sent mail by itself. Uploading another would duplicate it.
pub fn server_keeps_sent_copy(config: &AccountConfig) -> bool {
    config.protocol == Protocol::Jmap
        || config.outgoing.as_ref().is_some_and(|endpoint| {
            let host = endpoint.host.to_lowercase();
            ["smtp.gmail.com", "smtp.office365.com", "smtp-mail.outlook.com"]
                .contains(&host.as_str())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_valid_and_providers_recognised() {
        for &provider in Provider::ALL {
            for &protocol in Protocol::ALL {
                if let Some(preset) = preset(provider, protocol) {
                    preset.incoming.validate().unwrap();
                    assert_eq!(preset.outgoing.is_none(), protocol == Protocol::Jmap);
                }
            }
        }
        assert_eq!(provider_of("a@Yahoo.co.uk"), Some(Provider::Yahoo));
        assert_eq!(provider_of("a@gmail.com"), Some(Provider::Google));
        assert_eq!(provider_of("a@example.com"), None);
    }
}
