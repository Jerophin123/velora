//! # velora-auth
//!
//! **Responsibility:** the interface to the system's credential store, OAuth sign-in, and turning
//! an account into the credentials for a connection.

mod oauth;
mod vault;

pub use oauth::{
    OAuthClient, OAuthClients, OAuthError, OAuthFlow, RedirectHost, TokenSet, refresh,
};
pub use vault::{CredentialStore, CredentialStoreError, MemoryStore, Vault};
