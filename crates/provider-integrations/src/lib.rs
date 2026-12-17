//! # velora-provider-integrations
//!
//! **Responsibility:** settings of well-known mail providers and discovery of all others.

mod discovery;
mod presets;

pub use discovery::{Discovered, discover};
pub use presets::{Preset, preset, provider_of, server_keeps_sent_copy};
