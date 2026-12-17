use std::fmt;

use zeroize::Zeroizing;

/// A password or token. Cannot be printed or serialised, and is wiped from memory when dropped.
#[derive(Clone, PartialEq, Eq)]
pub struct Secret(Zeroizing<String>);

impl Secret {
    pub fn new(value: String) -> Self {
        Self(Zeroizing::new(value))
    }

    /// Use only where the value is handed to a server or the credential store.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(…)")
    }
}

/// What a session signs in with.
#[derive(Debug, Clone)]
pub enum Credentials {
    Password { username: String, password: Secret },
    OAuth { username: String, access_token: Secret },
}

impl Credentials {
    pub fn username(&self) -> &str {
        match self {
            Self::Password { username, .. } | Self::OAuth { username, .. } => username,
        }
    }

    /// The SASL XOAUTH2 message, before base64.
    pub fn xoauth2(username: &str, access_token: &Secret) -> Zeroizing<String> {
        Zeroizing::new(format!("user={username}\x01auth=Bearer {}\x01\x01", access_token.expose()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_do_not_print() {
        let credentials = Credentials::Password {
            username: "ann".into(),
            password: Secret::new("hunter2".into()),
        };
        assert!(!format!("{credentials:?}").contains("hunter2"));
    }
}
