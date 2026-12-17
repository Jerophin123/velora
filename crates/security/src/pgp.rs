use std::io::Read;

use pgp::{
    composed::{
        ArmorOptions, Deserializable, DetachedSignature, EncryptionCaps, KeyType, Message,
        MessageBuilder, SecretKeyParamsBuilder, SignedPublicKey, SignedPublicSubKey,
        SignedSecretKey, SubkeyParamsBuilder,
    },
    crypto::{ecc_curve::ECCCurve, hash::HashAlgorithm, sym::SymmetricKeyAlgorithm},
    packet::{PublicKey, PublicSubkey, Signature, SignatureType},
    ser::Serialize,
    types::{KeyDetails, Password, SigningKey, VerifyingKey},
};
use rand_pgp::thread_rng;
use velora_domain::{Address, SignatureStatus};
use velora_protocol_core::Secret;

/// A decrypted message larger than this is refused, since compressed data can expand enormously.
const MAX_PLAINTEXT: u64 = 256 * 1024 * 1024;
/// The `micalg` value that belongs to [`sign`].
pub const SIGNATURE_DIGEST: &str = "pgp-sha512";

#[derive(Debug, thiserror::Error)]
pub enum PgpError {
    #[error("this is not an OpenPGP key")]
    NotAKey,
    #[error("the key has no usable user ID or is not correctly signed by itself")]
    InvalidKey,
    #[error("the passphrase is wrong")]
    Passphrase,
    #[error("the private key is missing from the file")]
    NoPrivateKey,
    #[error("the key for {0} has expired, was revoked, or cannot be used for encryption")]
    CannotEncrypt(String),
    #[error("your key has expired, was revoked, or cannot be used for signing")]
    CannotSign,
    #[error("none of your keys can open this message")]
    NoMatchingKey,
    #[error("the message is damaged or was changed on its way")]
    Damaged,
    #[error("the message is too large to open")]
    TooLarge,
    #[error("OpenPGP failed: {0}")]
    Library(String),
}

fn library(error: impl std::fmt::Display) -> PgpError {
    PgpError::Library(error.to_string())
}

/// Somebody's public key. Everything in it is signed by its primary key.
#[derive(Debug, Clone)]
pub struct Certificate(SignedPublicKey);

/// A key pair as it is kept in the operating system's credential store.
pub struct PrivateKey(SignedSecretKey);

enum Signer<'a> {
    Primary(&'a PublicKey),
    Subkey(&'a PublicSubkey),
}

impl Signer<'_> {
    fn key(&self) -> &dyn VerifyingKey {
        match self {
            Self::Primary(key) => *key,
            Self::Subkey(key) => *key,
        }
    }
}

/// When a key or subkey may be used, in seconds.
struct Validity {
    from: u64,
    until: Option<u64>,
    revoked: bool,
}

impl Validity {
    fn covers(&self, at: u64) -> bool {
        !self.revoked && at >= self.from && self.until.is_none_or(|until| at < until)
    }
}

fn newest<'a>(signatures: impl Iterator<Item = &'a Signature>) -> Option<&'a Signature> {
    signatures.max_by_key(|signature| signature.created().map_or(0, |at| at.as_secs()))
}

fn seconds_now() -> u64 {
    u64::try_from(velora_domain::now_ms()).unwrap_or(0) / 1000
}

impl Certificate {
    /// Reads an armored or binary public key. Signatures made by others are dropped, and so is
    /// everything that the key's owner has not signed.
    pub fn parse(data: &[u8]) -> Result<Self, PgpError> {
        let key = if data.trim_ascii_start().starts_with(b"-----BEGIN") {
            SignedPublicKey::from_armor_single(data).map(|(key, _)| key)
        } else {
            SignedPublicKey::from_bytes(data)
        };
        Self::checked(key.map_err(|_| PgpError::NotAKey)?)
    }

    fn checked(mut key: SignedPublicKey) -> Result<Self, PgpError> {
        let primary = key.primary_key.clone();
        for user in &mut key.details.users {
            user.signatures.retain(|signature| {
                signature.verify_certification(&primary, pgp::types::Tag::UserId, &user.id).is_ok()
            });
        }
        key.details.users.retain(|user| {
            let newest = newest(user.signatures.iter());
            newest.is_some_and(|s| s.typ() != Some(SignatureType::CertRevocation))
        });
        key.details.user_attributes.clear();
        key.details.direct_signatures.retain(|signature| signature.verify_key(&primary).is_ok());
        key.details
            .revocation_signatures
            .retain(|signature| signature.verify_key(&primary).is_ok());
        key.public_subkeys.retain_mut(|subkey| {
            let SignedPublicSubKey { key, signatures } = subkey;
            signatures.retain(|signature| {
                SignedPublicSubKey::new(key.clone(), vec![signature.clone()])
                    .verify_bindings(&primary)
                    .is_ok()
            });
            !signatures.is_empty()
        });
        if key.details.users.is_empty() || key.verify_bindings().is_err() {
            return Err(PgpError::InvalidKey);
        }
        Ok(Self(key))
    }

    pub fn fingerprint(&self) -> String {
        self.0.primary_key.fingerprint().to_string().to_uppercase()
    }

    /// The people this key says it belongs to, the primary one first.
    pub fn users(&self) -> Vec<Address> {
        let mut users: Vec<_> = self.0.details.users.iter().collect();
        users.sort_by_key(|user| !user.is_primary());
        users
            .into_iter()
            .filter_map(|user| {
                let id = String::from_utf8_lossy(user.id.id()).into_owned();
                match id.rsplit_once('<') {
                    Some((name, email)) => {
                        Some(Address::new(name.trim(), email.trim_end().trim_end_matches('>')))
                    }
                    None => id.contains('@').then(|| Address::new("", id.trim())),
                }
            })
            .collect()
    }

    fn validity(&self) -> Validity {
        let certifications = self.0.details.users.iter().flat_map(|user| &user.signatures);
        let signature = newest(certifications.chain(&self.0.details.direct_signatures));
        let from = u64::from(self.0.primary_key.created_at().as_secs());
        Validity {
            from,
            until: expiry(from, signature),
            revoked: !self.0.details.revocation_signatures.is_empty(),
        }
    }

    /// When the key stops working, in milliseconds.
    pub fn expires_at(&self) -> Option<i64> {
        self.validity().until.and_then(|seconds| i64::try_from(seconds * 1000).ok())
    }

    pub fn is_usable(&self) -> bool {
        self.encryption_subkey().is_some()
    }

    fn encryption_subkey(&self) -> Option<&SignedPublicSubKey> {
        let now = seconds_now();
        if !self.validity().covers(now) {
            return None;
        }
        self.0
            .public_subkeys
            .iter()
            .filter(|subkey| {
                let (validity, signature) = subkey_validity(subkey);
                let flags = signature.map(Signature::key_flags).unwrap_or_default();
                validity.covers(now) && (flags.encrypt_comms() || flags.encrypt_storage())
            })
            .max_by_key(|subkey| subkey.key.created_at().as_secs())
    }

    /// The parts that may sign messages, with their validity.
    fn signers(&self) -> Vec<(Signer<'_>, Validity)> {
        let mut signers = Vec::new();
        let certifications = self.0.details.users.iter().flat_map(|user| &user.signatures);
        if newest(certifications).is_some_and(|signature| signature.key_flags().sign()) {
            signers.push((Signer::Primary(&self.0.primary_key), self.validity()));
        }
        for subkey in &self.0.public_subkeys {
            let (validity, signature) = subkey_validity(subkey);
            if signature.is_some_and(|signature| signature.key_flags().sign()) {
                signers.push((Signer::Subkey(&subkey.key), validity));
            }
        }
        signers
    }

    pub fn to_armored(&self) -> Result<String, PgpError> {
        self.0.to_armored_string(ArmorOptions::default()).map_err(library)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, PgpError> {
        self.0.to_bytes().map_err(library)
    }
}

fn expiry(from: u64, signature: Option<&Signature>) -> Option<u64> {
    Some(from + u64::from(signature?.key_expiration_time()?.as_secs()?))
}

fn subkey_validity(subkey: &SignedPublicSubKey) -> (Validity, Option<&Signature>) {
    let bindings =
        subkey.signatures.iter().filter(|s| s.typ() == Some(SignatureType::SubkeyBinding));
    let signature = newest(bindings);
    let from = u64::from(subkey.key.created_at().as_secs());
    let revoked =
        subkey.signatures.iter().any(|s| s.typ() == Some(SignatureType::SubkeyRevocation));
    (Validity { from, until: expiry(from, signature), revoked }, signature)
}

impl PrivateKey {
    /// Creates a key pair with separate parts for signing and encryption.
    pub fn generate(owner: &Address) -> Result<Self, PgpError> {
        let mut signing = SubkeyParamsBuilder::default();
        signing.key_type(KeyType::Ed25519Legacy).can_sign(true).can_encrypt(EncryptionCaps::None);
        let mut encryption = SubkeyParamsBuilder::default();
        encryption
            .key_type(KeyType::ECDH(ECCCurve::Curve25519Legacy))
            .can_sign(false)
            .can_encrypt(EncryptionCaps::All);
        let name = owner.name.replace(['<', '>'], "");
        let mut key = SecretKeyParamsBuilder::default();
        key.key_type(KeyType::Ed25519Legacy)
            .can_certify(true)
            .can_sign(false)
            .can_encrypt(EncryptionCaps::None)
            .primary_user_id(format!("{name} <{}>", owner.email).trim().to_owned())
            .subkeys(vec![signing.build().map_err(library)?, encryption.build().map_err(library)?]);
        key.build().map_err(library)?.generate(thread_rng()).map(Self).map_err(library)
    }

    /// Reads a private key and removes its passphrase, because the credential store protects it.
    pub fn import(data: &[u8], passphrase: &Secret) -> Result<Self, PgpError> {
        let key = if data.trim_ascii_start().starts_with(b"-----BEGIN") {
            SignedSecretKey::from_armor_single(data).map(|(key, _)| key)
        } else {
            SignedSecretKey::from_bytes(data)
        };
        let mut key = key.map_err(|_| match Certificate::parse(data) {
            Ok(_) => PgpError::NoPrivateKey,
            Err(error) => error,
        })?;
        let passphrase = Password::from(passphrase.expose());
        key.primary_key.remove_password(&passphrase).map_err(|_| PgpError::Passphrase)?;
        for subkey in &mut key.secret_subkeys {
            subkey.key.remove_password(&passphrase).map_err(|_| PgpError::Passphrase)?;
        }
        let key = Self(key);
        key.certificate()?;
        Ok(key)
    }

    pub fn certificate(&self) -> Result<Certificate, PgpError> {
        Certificate::checked(self.0.to_public_key())
    }

    /// For the credential store and for exporting a backup. Not protected by a passphrase.
    pub fn to_armored(&self) -> Result<Secret, PgpError> {
        self.0.to_armored_string(ArmorOptions::default()).map(Secret::new).map_err(library)
    }

    fn signer(&self) -> Result<&dyn SigningKey, PgpError> {
        let certificate = self.certificate()?;
        let now = seconds_now();
        if !certificate.validity().covers(now) {
            return Err(PgpError::CannotSign);
        }
        for (key, validity) in certificate.signers().iter().rev() {
            if !validity.covers(now) {
                continue;
            }
            let wanted = key.key().fingerprint();
            if let Some(subkey) =
                self.0.secret_subkeys.iter().find(|s| s.key.fingerprint() == wanted)
            {
                return Ok(&subkey.key);
            }
            if self.0.primary_key.fingerprint() == wanted {
                return Ok(&self.0.primary_key);
            }
        }
        Err(PgpError::CannotSign)
    }
}

/// Makes a detached, armored signature.
pub fn sign(content: &[u8], key: &PrivateKey) -> Result<String, PgpError> {
    let signer = key.signer()?;
    DetachedSignature::sign_binary_data(
        thread_rng(),
        &Box::new(signer),
        &Password::empty(),
        HashAlgorithm::Sha512,
        content,
    )
    .and_then(|signature| signature.to_armored_string(ArmorOptions::default()))
    .map_err(library)
}

/// Whom a message is encrypted for.
pub struct Recipient {
    pub certificate: Certificate,
    /// For blind copies: the message does not say which key this is.
    pub hidden: bool,
}

/// Encrypts for every recipient. With `signer`, the signature is inside the encrypted part.
pub fn encrypt(
    content: &[u8],
    recipients: &[Recipient],
    signer: Option<&PrivateKey>,
) -> Result<String, PgpError> {
    let mut builder = MessageBuilder::from_bytes("", content.to_vec())
        .seipd_v1(thread_rng(), SymmetricKeyAlgorithm::AES256);
    for Recipient { certificate: recipient, hidden } in recipients {
        let who = || {
            recipient
                .users()
                .first()
                .map_or_else(|| recipient.fingerprint(), |user| user.email.clone())
        };
        let key = recipient.encryption_subkey().ok_or_else(|| PgpError::CannotEncrypt(who()))?;
        if *hidden {
            builder.encrypt_to_key_anonymous(thread_rng(), &key.key).map_err(library)?;
        } else {
            builder.encrypt_to_key(thread_rng(), &key.key).map_err(library)?;
        }
    }
    let signer = signer.map(PrivateKey::signer).transpose()?;
    if let Some(signer) = signer {
        builder.sign(signer, Password::empty(), HashAlgorithm::Sha512);
    }
    builder.to_armored_string(thread_rng(), ArmorOptions::default()).map_err(library)
}

/// Opens an encrypted message. The status says who signed it, if anyone did.
pub fn decrypt(
    data: &[u8],
    keys: &[PrivateKey],
    known: &[Certificate],
    from: &str,
) -> Result<(Vec<u8>, Option<SignatureStatus>), PgpError> {
    let message = if data.trim_ascii_start().starts_with(b"-----BEGIN") {
        Message::from_armor(data).map(|(message, _)| message)
    } else {
        Message::from_bytes(data)
    };
    let message = message.map_err(|_| PgpError::Damaged)?;
    if !message.is_encrypted() {
        return Err(PgpError::Damaged);
    }
    let keys: Vec<_> = keys.iter().map(|key| &key.0).collect();
    let empty = Password::empty();
    let mut message =
        message.decrypt_with_keys(vec![&empty], keys).map_err(|error| match error {
            pgp::errors::Error::MissingKey => PgpError::NoMatchingKey,
            _ => PgpError::Damaged,
        })?;
    while message.is_compressed() {
        message = message.decompress().map_err(|_| PgpError::Damaged)?;
    }
    let mut content = Vec::new();
    // Reading to the end also checks the integrity protection.
    (&mut message)
        .take(MAX_PLAINTEXT + 1)
        .read_to_end(&mut content)
        .map_err(|_| PgpError::Damaged)?;
    if content.len() as u64 > MAX_PLAINTEXT {
        return Err(PgpError::TooLarge);
    }
    let Message::Signed { reader, .. } = &message else { return Ok((content, None)) };
    let Ok(Some(signature)) = reader.signature(0) else {
        return Ok((
            content,
            Some(SignatureStatus::Invalid { reason: "The signature is incomplete.".into() }),
        ));
    };
    let status = judge(signature, known, from, |signer| message.verify(signer.key()).is_ok());
    Ok((content, Some(status)))
}

/// Checks a detached signature. `from` is the sender the message claims to have.
pub fn verify(
    content: &[u8],
    signature: &[u8],
    known: &[Certificate],
    from: &str,
) -> SignatureStatus {
    let parsed = if signature.trim_ascii_start().starts_with(b"-----BEGIN") {
        DetachedSignature::from_armor_single(signature).map(|(signature, _)| signature)
    } else {
        DetachedSignature::from_bytes(signature)
    };
    let Ok(DetachedSignature { signature }) = parsed else {
        return SignatureStatus::Invalid { reason: "The signature cannot be read.".into() };
    };
    judge(&signature, known, from, |signer| match signer {
        Signer::Primary(key) => signature.verify(*key, content).is_ok(),
        Signer::Subkey(key) => signature.verify(*key, content).is_ok(),
    })
}

fn judge(
    signature: &Signature,
    known: &[Certificate],
    from: &str,
    check: impl Fn(&Signer<'_>) -> bool,
) -> SignatureStatus {
    let fingerprints: Vec<String> =
        signature.issuer_fingerprint().iter().map(ToString::to_string).collect();
    let ids = signature.issuer_key_id();
    let found = known.iter().find_map(|certificate| {
        let mut signers = certificate.signers().into_iter();
        let (key, validity) = signers.find(|(key, _)| {
            if fingerprints.is_empty() {
                ids.iter().any(|id| **id == key.key().legacy_key_id())
            } else {
                fingerprints.contains(&key.key().fingerprint().to_string())
            }
        })?;
        Some((certificate, key, validity))
    });
    let Some((certificate, key, validity)) = found else {
        let id = fingerprints.first().cloned().or_else(|| ids.first().map(ToString::to_string));
        return SignatureStatus::UnknownKey { key_id: id.unwrap_or_default().to_uppercase() };
    };
    if !check(&key) {
        return SignatureStatus::Invalid {
            reason: "The message was changed after it was signed.".into(),
        };
    }
    let users = certificate.users();
    let signer = users.iter().find(|user| user.email.eq_ignore_ascii_case(from));
    let name = signer
        .or(users.first())
        .map_or_else(|| certificate.fingerprint(), |user| user.email.clone());
    let untrusted =
        |reason: &str| SignatureStatus::Untrusted { signer: name.clone(), reason: reason.into() };
    let at = signature.created().map_or(0, |at| u64::from(at.as_secs()));
    if !validity.covers(at) || !certificate.validity().covers(at) {
        return untrusted("The key had expired or was revoked.");
    }
    if at > seconds_now() + 86_400 {
        return untrusted("The signature is dated in the future.");
    }
    if signer.is_none() {
        return untrusted("The key belongs to someone other than the sender.");
    }
    SignatureStatus::Valid { signer: name }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(certificate: &Certificate, hidden: bool) -> Recipient {
        Recipient { certificate: certificate.clone(), hidden }
    }

    fn person(name: &str) -> (PrivateKey, Certificate) {
        let key = PrivateKey::generate(&Address::new(name, format!("{name}@x.example"))).unwrap();
        let certificate =
            Certificate::parse(key.certificate().unwrap().to_armored().unwrap().as_bytes())
                .unwrap();
        (key, certificate)
    }

    #[test]
    fn encrypts_for_recipients_only_and_proves_the_sender() {
        let (ann, ann_public) = person("ann");
        let (bo, bo_public) = person("bo");
        let (eve, _) = person("eve");
        let armored =
            encrypt(b"the plan", &[to(&bo_public, true), to(&ann_public, false)], Some(&ann))
                .unwrap();
        assert!(!armored.contains("plan"));

        let (content, signature) =
            decrypt(armored.as_bytes(), &[bo], std::slice::from_ref(&ann_public), "ann@x.example")
                .unwrap();
        assert_eq!(content, b"the plan");
        assert_eq!(signature, Some(SignatureStatus::Valid { signer: "ann@x.example".into() }));
        assert!(matches!(
            decrypt(armored.as_bytes(), &[eve], &[], ""),
            Err(PgpError::NoMatchingKey)
        ));

        // The same message under another sender's name must not look genuine.
        let (_, signature) =
            decrypt(armored.as_bytes(), &[ann], &[ann_public], "bo@x.example").unwrap();
        assert!(matches!(signature, Some(SignatureStatus::Untrusted { .. })));
        assert!(matches!(
            decrypt(
                armored.as_bytes(),
                &[PrivateKey::generate(&Address::new("", "z@x.example")).unwrap()],
                &[],
                ""
            ),
            Err(PgpError::NoMatchingKey)
        ));
    }

    #[test]
    fn detached_signatures_notice_changes_and_unknown_keys() {
        let (ann, public) = person("ann");
        let signature = sign(b"content", &ann).unwrap();
        let known = [public];
        assert!(matches!(
            verify(b"content", signature.as_bytes(), &known, "ann@x.example"),
            SignatureStatus::Valid { .. }
        ));
        assert!(matches!(
            verify(b"Content", signature.as_bytes(), &known, "ann@x.example"),
            SignatureStatus::Invalid { .. }
        ));
        assert!(matches!(
            verify(b"content", signature.as_bytes(), &[], "ann@x.example"),
            SignatureStatus::UnknownKey { .. }
        ));
        assert!(matches!(verify(b"content", b"junk", &known, ""), SignatureStatus::Invalid { .. }));
    }

    #[test]
    fn changed_ciphertext_is_refused() {
        let (ann, public) = person("ann");
        let armored = encrypt(&[b'a'; 4000], &[to(&public, false)], None).unwrap();
        let mut lines: Vec<String> = armored.lines().map(str::to_owned).collect();
        let middle = lines.len() / 2;
        let changed: String =
            lines[middle].chars().map(|c| if c == 'A' { 'B' } else { 'A' }).collect();
        lines[middle] = changed;
        assert!(decrypt(lines.join("\n").as_bytes(), &[ann], &[], "").is_err());
    }

    #[test]
    fn private_keys_round_trip_and_public_ones_are_not_mistaken_for_them() {
        let (ann, public) = person("ann");
        let stored = ann.to_armored().unwrap();
        let again =
            PrivateKey::import(stored.expose().as_bytes(), &Secret::new(String::new())).unwrap();
        assert_eq!(again.certificate().unwrap().fingerprint(), public.fingerprint());
        assert_eq!(public.users(), [Address::new("ann", "ann@x.example")]);
        let armored = public.to_armored().unwrap();
        let error = PrivateKey::import(armored.as_bytes(), &Secret::new(String::new()));
        assert!(matches!(error, Err(PgpError::NoPrivateKey)));
        assert!(matches!(Certificate::parse(b"hello"), Err(PgpError::NotAKey)));
        assert!(Certificate::parse(stored.expose().as_bytes()).is_err());
    }
}
