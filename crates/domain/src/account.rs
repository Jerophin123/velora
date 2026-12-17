use crate::{AccountId, Address, IdentityId};

stored_enum!(Provider { Google = "google", Microsoft = "microsoft", Yahoo = "yahoo", Fastmail = "fastmail", Custom = "custom" });
stored_enum!(Protocol { Imap = "imap", Pop3 = "pop3", Jmap = "jmap" });
stored_enum!(
    /// How a connection is encrypted. `None` is for old servers that cannot do it. VELORA never
    /// suggests it or falls back to it.
    Security { Tls = "tls", StartTls = "startTls", None = "none" }
);
stored_enum!(
    /// How to sign in to the outgoing server: like the incoming one, with its own user name and
    /// password, or not at all.
    OutgoingSignIn { Same = "same", Own = "own", None = "none" }
);
stored_enum!(AuthMethod { Password = "password", OAuth = "oauth" });

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValidationError {
    #[error("“{0}” is not a valid email address")]
    Address(String),
    #[error("The {0} cannot be empty")]
    Empty(&'static str),
    #[error("The {0} contains a character that is not allowed")]
    ControlCharacter(&'static str),
    #[error("“{0}” is not a valid server name")]
    Host(String),
    #[error("The port must be between 1 and 65535")]
    Port,
    #[error("Add at least one recipient")]
    NoRecipients,
    #[error("{0}")]
    Other(&'static str),
}

entity! {
    #[derive(Eq)]
    pub struct Endpoint {
        pub host: String,
        pub port: u16,
        pub security: Security,
    }
}

impl Endpoint {
    pub fn new(host: impl Into<String>, port: u16, security: Security) -> Self {
        Self { host: host.into(), port, security }
    }

    pub fn validate(&self) -> Result<(), ValidationError> {
        let valid = !self.host.is_empty()
            && self.host.len() <= 253
            && self.host.chars().all(|c| c.is_alphanumeric() || ".-:".contains(c));
        if !valid {
            return Err(ValidationError::Host(self.host.clone()));
        }
        if self.port == 0 {
            return Err(ValidationError::Port);
        }
        Ok(())
    }
}

entity! {
    /// Everything needed to connect to an account, except its secrets.
    #[derive(Eq)]
    pub struct AccountConfig {
        pub name: String,
        pub email: String,
        pub provider: Provider,
        pub protocol: Protocol,
        pub auth: AuthMethod,
        pub username: String,
        /// For JMAP, the host that serves `/.well-known/jmap`.
        pub incoming: Endpoint,
        /// SMTP submission. JMAP accounts send through JMAP and have none.
        pub outgoing: Option<Endpoint>,
        pub outgoing_sign_in: OutgoingSignIn,
        /// Only used when the outgoing server has its own sign-in.
        pub outgoing_username: String,
        /// Download message bodies from this many days back. Older ones load when opened.
        pub sync_days: u32,
        /// POP3 only: remove messages from the server this many days after download.
        pub delete_after_days: Option<u32>,
    }
}

impl AccountConfig {
    pub fn validate(&self) -> Result<(), ValidationError> {
        Address::new(self.name.clone(), self.email.clone()).validate()?;
        if self.name.trim().is_empty() {
            return Err(ValidationError::Empty("account name"));
        }
        if self.username.is_empty() {
            return Err(ValidationError::Empty("user name"));
        }
        if [&self.username, &self.outgoing_username]
            .iter()
            .any(|name| name.contains(char::is_control))
        {
            return Err(ValidationError::ControlCharacter("user name"));
        }
        if self.outgoing_sign_in == OutgoingSignIn::Own && self.outgoing_username.is_empty() {
            return Err(ValidationError::Empty("user name of the outgoing server"));
        }
        // Standards forbid sending these tokens in the clear.
        let exposed = self.incoming.security == Security::None
            || (self.outgoing_sign_in == OutgoingSignIn::Same
                && self.outgoing.as_ref().is_some_and(|o| o.security == Security::None));
        if exposed && self.auth == AuthMethod::OAuth {
            return Err(ValidationError::Other(
                "Signing in with the browser needs encrypted servers",
            ));
        }
        if self.protocol == Protocol::Jmap && self.incoming.security != Security::Tls {
            return Err(ValidationError::Other("JMAP always uses TLS"));
        }
        self.incoming.validate()?;
        match (&self.outgoing, self.protocol) {
            (Some(outgoing), _) => outgoing.validate(),
            (None, Protocol::Jmap) => Ok(()),
            (None, _) => Err(ValidationError::Empty("outgoing server")),
        }
    }
}

entity! {
    #[derive(Eq)]
    pub struct Account {
        pub id: AccountId,
        #[serde(flatten)]
        pub config: AccountConfig,
        pub last_sync_at: Option<i64>,
    }
}

entity! {
    /// A name and address to send from.
    #[derive(Eq)]
    pub struct Identity {
        pub id: IdentityId,
        pub account_id: AccountId,
        pub name: String,
        pub email: String,
        /// Plain text, added below new messages.
        pub signature: String,
        pub is_default: bool,
    }
}

impl Identity {
    pub fn address(&self) -> Address {
        Address::new(self.name.clone(), self.email.clone())
    }
}

entity! {
    /// What an account is doing right now. Kept in memory only.
    #[derive(Eq)]
    #[serde(tag = "state", rename_all_fields = "camelCase")]
    pub enum AccountStatus {
        /// Opening a connection, for the first time or again.
        Connecting { again: bool },
        /// Everything on the server has been read.
        Idle,
        Syncing { mailbox: String },
        /// Could not be reached. Retries on its own.
        Offline { message: String, retry_at: i64 },
        /// The server answered, but something went wrong. Retries on its own.
        Failed { message: String, retry_at: i64 },
        /// Needs the user: the password or sign-in was rejected.
        NeedsAuth { message: String },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> AccountConfig {
        AccountConfig {
            name: "Old".into(),
            email: "ann@example.org".into(),
            provider: Provider::Custom,
            protocol: Protocol::Imap,
            auth: AuthMethod::Password,
            username: "ann".into(),
            incoming: Endpoint::new("mail.example.org", 143, Security::None),
            outgoing: Some(Endpoint::new("mail.example.org", 25, Security::None)),
            outgoing_sign_in: OutgoingSignIn::Same,
            outgoing_username: String::new(),
            sync_days: 30,
            delete_after_days: None,
        }
    }

    #[test]
    fn servers_without_encryption_never_receive_tokens() {
        config().validate().unwrap();
        let oauth = AccountConfig { auth: AuthMethod::OAuth, ..config() };
        assert!(oauth.validate().is_err());
        let incoming = Endpoint::new("mail.example.org", 993, Security::Tls);
        let half = AccountConfig { incoming, ..oauth };
        assert!(half.validate().is_err());
        AccountConfig { outgoing_sign_in: OutgoingSignIn::None, ..half }.validate().unwrap();
        assert!(AccountConfig { protocol: Protocol::Jmap, ..config() }.validate().is_err());
    }

    #[test]
    fn an_own_outgoing_sign_in_needs_a_user_name() {
        let own = AccountConfig { outgoing_sign_in: OutgoingSignIn::Own, ..config() };
        assert!(own.validate().is_err());
        AccountConfig { outgoing_username: "relay".into(), ..own }.validate().unwrap();
    }
}
