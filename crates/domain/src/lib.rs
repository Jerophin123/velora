//! # velora-domain
//!
//! **Responsibility:** provider-independent entities, typed identifiers and domain validation.
//!
//! Times are milliseconds since the Unix epoch, in UTC.

/// Derives the traits every entity needs, plus TypeScript types in tests.
macro_rules! entity {
    ($(#[$meta:meta])* pub $kind:ident $name:ident $body:tt) => {
        #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
        #[cfg_attr(any(test, feature = "ts"), derive(ts_rs::TS), ts(export))]
        #[serde(rename_all = "camelCase")]
        $(#[$meta])*
        pub $kind $name $body
    };
}

/// A fieldless enum stored in the database by its camelCase name.
macro_rules! stored_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$vmeta:meta])* $variant:ident = $text:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
        #[cfg_attr(any(test, feature = "ts"), derive(ts_rs::TS), ts(export))]
        pub enum $name { $($(#[$vmeta])* #[serde(rename = $text)] $variant),+ }

        impl $name {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub const fn as_str(self) -> &'static str {
                match self { $(Self::$variant => $text),+ }
            }
            pub fn parse(text: &str) -> Option<Self> {
                match text { $($text => Some(Self::$variant),)+ _ => None }
            }
        }
    };
}

mod account;
mod address;
mod classify;
mod compose;
mod ids;
mod incoming;
mod mailbox;
mod message;
mod organise;
mod search;
mod statistics;
mod workspace;

pub use account::*;
pub use address::*;
pub use classify::*;
pub use compose::*;
pub use ids::*;
pub use incoming::*;
pub use mailbox::*;
pub use message::*;
pub use organise::*;
pub use search::*;
pub use statistics::*;
pub use workspace::*;

/// Milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    let elapsed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    elapsed.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}
