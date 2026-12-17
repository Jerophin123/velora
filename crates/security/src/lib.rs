//! # velora-security
//!
//! **Responsibility:** OpenPGP encryption, signing and key handling, on top of rPGP. All
//! cryptography is in that library; this crate decides which keys may be used for what.

pub mod pgp;
