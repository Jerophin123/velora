//! # velora-application-services
//!
//! **Responsibility:** what a person can do with VELORA, independent of any user interface:
//! accounts, reading and organising mail, writing, keys, backups and settings.

macro_rules! dto {
    ($(#[$meta:meta])* pub $kind:ident $name:ident $body:tt) => {
        #[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
        #[cfg_attr(test, derive(ts_rs::TS), ts(export))]
        #[serde(rename_all = "camelCase")]
        $(#[$meta])*
        pub $kind $name $body
    };
}

pub mod accounts;
pub mod assistant;
pub mod compose;
mod error;
pub mod keys;
pub mod mail;
pub mod maintenance;
pub mod reading;
pub mod settings;
pub mod workspace;

use std::sync::Arc;

use velora_auth::Vault;
use velora_protocol_core::Tls;
use velora_storage::{Database, FileStore};
use velora_sync_engine::Engine;

pub use error::{ErrorKind, Result, ServiceError};
pub use velora_sync_engine::{Event, MailChange, SyncError};

/// Everything the mail services work with. Cloning is cheap.
#[derive(Clone)]
pub struct Services {
    pub(crate) db: Database,
    pub(crate) files: FileStore,
    pub(crate) vault: Vault,
    pub(crate) tls: Tls,
    pub(crate) engine: Engine,
    sign_ins: Arc<accounts::SignIns>,
    opened: Arc<reading::Opened>,
}

impl Services {
    pub fn new(db: Database, files: FileStore, vault: Vault, tls: Tls) -> Self {
        let engine = Engine::new(db.clone(), files.clone(), vault.clone(), tls.clone());
        Self { db, files, vault, tls, engine, sign_ins: Arc::default(), opened: Arc::default() }
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }
}
