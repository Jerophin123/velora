use keyring::{Entry, Error};
use velora_auth::{CredentialStore, CredentialStoreError};
use velora_protocol_core::Secret;

/// Windows limits an entry to 2560 bytes, stored as UTF-16. Keys and some tokens are longer, so
/// they are split.
const CHUNK: usize = 1200;

/// The Credential Manager on Windows, the Keychain on macOS and the Secret Service on Linux.
pub struct SystemCredentialStore {
    service: String,
}

fn failed(error: Error) -> CredentialStoreError {
    // `BadEncoding` would show the stored value.
    CredentialStoreError(match error {
        Error::BadEncoding(_) | Error::BadDataFormat(..) => "a stored entry is damaged".into(),
        other => other.to_string(),
    })
}

impl SystemCredentialStore {
    pub fn new(service: &str) -> Self {
        Self { service: service.to_owned() }
    }

    fn entry(&self, key: &str, part: usize) -> Result<Entry, CredentialStoreError> {
        let name = if part == 0 { key.to_owned() } else { format!("{key}#{part}") };
        Entry::new(&self.service, &name).map_err(failed)
    }

    fn read(&self, key: &str, part: usize) -> Result<Option<Secret>, CredentialStoreError> {
        match self.entry(key, part)?.get_password() {
            Ok(text) => Ok(Some(Secret::new(text))),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(failed(error)),
        }
    }

    fn remove(&self, key: &str, part: usize) -> Result<bool, CredentialStoreError> {
        match self.entry(key, part)?.delete_credential() {
            Ok(()) => Ok(true),
            Err(Error::NoEntry) => Ok(false),
            Err(error) => Err(failed(error)),
        }
    }
}

/// The first entry starts with the number of parts, so a missing one is noticed.
impl CredentialStore for SystemCredentialStore {
    fn get(&self, key: &str) -> Result<Option<Secret>, CredentialStoreError> {
        let damaged = || CredentialStoreError("a stored entry is damaged".into());
        let Some(first) = self.read(key, 0)? else { return Ok(None) };
        let (count, start) = first.expose().split_once(':').ok_or_else(damaged)?;
        let count: usize = count.parse().map_err(|_| damaged())?;
        let mut whole = start.to_owned();
        for part in 1..count {
            whole.push_str(self.read(key, part)?.ok_or_else(damaged)?.expose());
        }
        Ok(Some(Secret::new(whole)))
    }

    fn set(&self, key: &str, secret: &Secret) -> Result<(), CredentialStoreError> {
        let text = secret.expose();
        let mut parts = Vec::new();
        let mut rest = text;
        while rest.encode_utf16().count() > CHUNK {
            let mut units = 0;
            let end = rest
                .char_indices()
                .find(|(_, c)| {
                    units += c.len_utf16();
                    units > CHUNK
                })
                .map_or(rest.len(), |(index, _)| index);
            let (part, after) = rest.split_at(end);
            parts.push(part);
            rest = after;
        }
        parts.push(rest);
        // The first part goes last: until then, the entry is as it was or visibly incomplete.
        for (index, part) in parts.iter().enumerate().skip(1) {
            self.entry(key, index)?.set_password(part).map_err(failed)?;
        }
        let first = Secret::new(format!("{}:{}", parts.len(), parts[0]));
        self.entry(key, 0)?.set_password(first.expose()).map_err(failed)?;
        let mut leftover = parts.len();
        while self.remove(key, leftover)? {
            leftover += 1;
        }
        Ok(())
    }

    fn delete(&self, key: &str) -> Result<(), CredentialStoreError> {
        let mut part = 0;
        while self.remove(key, part)? {
            part += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Uses the real store of this computer. Build servers without one skip it.
    #[test]
    fn stores_long_secrets_and_removes_all_of_them() {
        if std::env::var_os("VELORA_SKIP_KEYRING").is_some() {
            return;
        }
        let store = SystemCredentialStore::new("VELORA test");
        let key = format!("test/{}", std::process::id());
        assert!(store.get(&key).unwrap().is_none());
        let long = Secret::new("pässwörd😀".repeat(500));
        store.set(&key, &long).unwrap();
        assert_eq!(store.get(&key).unwrap(), Some(long));
        let short = Secret::new("a:b".into());
        store.set(&key, &short).unwrap();
        assert_eq!(store.get(&key).unwrap(), Some(short));
        assert!(store.read(&key, 1).unwrap().is_none(), "no part of the old secret may stay");
        store.delete(&key).unwrap();
        assert!(store.get(&key).unwrap().is_none());
        store.delete(&key).unwrap();
    }
}
