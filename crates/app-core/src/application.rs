use std::{path::PathBuf, sync::Arc};

use velora_application_services::{
    Services,
    maintenance::{DATABASE_FILE, FILES_DIR},
    settings::{SettingsService, SettingsServiceError},
};
use velora_auth::{CredentialStore, OAuthClients, Vault};
use velora_domain::PrioritySignals;
use velora_protocol_core::{MailError, Tls};
use velora_settings::{AppSettings, SettingsPatch};
use velora_storage::{
    Database, DatabaseDiagnostics, FileStore, SqliteSettingsRepository, StorageError,
};

pub struct AppConfig {
    pub data_dir: PathBuf,
    pub credentials: Arc<dyn CredentialStore>,
    pub tls: Tls,
}

#[derive(Debug, thiserror::Error)]
pub enum StartupError {
    #[error("could not open the local database")]
    Storage(#[from] StorageError),
    #[error("could not put the backup in place")]
    Restore(#[source] std::io::Error),
    #[error("could not prepare secure connections")]
    Connections(#[from] MailError),
}

/// A running application core.
pub struct Application {
    database: Database,
    diagnostics: DatabaseDiagnostics,
    settings: SettingsService,
    mail: Services,
    data_dir: PathBuf,
}

impl Application {
    pub async fn start(config: AppConfig) -> Result<Self, StartupError> {
        let data_dir = config.data_dir;
        if crate::restore::apply(&data_dir).map_err(StartupError::Restore)? {
            tracing::info!("a backup was restored");
        }
        let database = Database::open(&data_dir.join(DATABASE_FILE)).await?;
        let diagnostics = database.diagnostics().await?;
        let settings =
            SettingsService::new(Arc::new(SqliteSettingsRepository::new(database.clone())));
        let vault =
            Vault::new(config.credentials, config.tls.clone(), OAuthClients::load(&data_dir));
        let files = FileStore::new(data_dir.join(FILES_DIR));
        let mail = Services::new(database.clone(), files, vault, config.tls);
        match settings.get().await {
            Ok(settings) => mail.engine().set_priority_signals(signals(&settings)),
            Err(error) => tracing::warn!(%error, "could not read the settings"),
        }
        mail.engine().start().await.map_err(|error| match error {
            velora_application_services::SyncError::Storage(error) => StartupError::Storage(error),
            velora_application_services::SyncError::Mail(error) => StartupError::Connections(error),
        })?;
        tracing::info!(
            schema_version = diagnostics.schema_version,
            sqlite_version = diagnostics.sqlite_version,
            "application core started"
        );
        Ok(Self { database, diagnostics, settings, mail, data_dir })
    }

    pub fn settings(&self) -> &SettingsService {
        &self.settings
    }

    /// Changes settings, and whatever the core does differently because of them.
    pub async fn settings_update(
        &self,
        patch: SettingsPatch,
    ) -> Result<AppSettings, SettingsServiceError> {
        let before = self.settings.get().await?;
        let settings = self.settings.update(patch).await?;
        self.settings_changed(&before, &settings).await;
        Ok(settings)
    }

    pub async fn settings_reset(&self) -> Result<AppSettings, SettingsServiceError> {
        let before = self.settings.get().await?;
        let settings = self.settings.reset().await?;
        self.settings_changed(&before, &settings).await;
        Ok(settings)
    }

    async fn settings_changed(&self, before: &AppSettings, now: &AppSettings) {
        if signals(before) != signals(now)
            && let Err(error) = self.mail.priority_signals_changed(signals(now)).await
        {
            tracing::warn!(%error, "mail could not be sorted again");
        }
    }

    pub fn mail(&self) -> &Services {
        &self.mail
    }

    pub fn diagnostics(&self) -> &DatabaseDiagnostics {
        &self.diagnostics
    }

    /// Where a backup waits for the next start, see [`Services::restore_prepare`].
    pub fn restore_staging(&self) -> PathBuf {
        self.data_dir.join(crate::restore::STAGING)
    }

    /// Stops synchronisation, finishes pending writes and releases the database. Later calls fail
    /// with a storage error.
    pub async fn shutdown(&self) {
        self.mail.engine().shutdown().await;
        // Whatever was committed is on disk already, so a connection that is still in use is no
        // reason to keep the program from ending.
        if tokio::time::timeout(CLOSING, self.database.close()).await.is_err() {
            tracing::warn!("the database was still in use when the application stopped");
        }
        tracing::info!("application core stopped");
    }
}

/// How long to wait for the last readers and writers of the database.
const CLOSING: std::time::Duration = std::time::Duration::from_secs(3);

fn signals(settings: &AppSettings) -> PrioritySignals {
    PrioritySignals {
        contacts: settings.priority_contacts,
        conversations: settings.priority_conversations,
        marked: settings.priority_marked,
    }
}

#[cfg(test)]
mod tests {
    use velora_auth::MemoryStore;
    use velora_settings::ThemePreference;

    use super::*;

    #[tokio::test]
    async fn settings_survive_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let config = || AppConfig {
            data_dir: dir.path().to_owned(),
            credentials: Arc::new(MemoryStore::default()),
            tls: Tls::new().unwrap(),
        };

        let first = Application::start(config()).await.unwrap();
        let patch = SettingsPatch { theme: Some(ThemePreference::Dark), ..Default::default() };
        first.settings().update(patch).await.unwrap();
        first.shutdown().await;
        assert!(first.settings().get().await.is_err(), "storage must be closed after shutdown");

        let second = Application::start(config()).await.unwrap();
        assert_eq!(second.settings().get().await.unwrap().theme, ThemePreference::Dark);
        second.shutdown().await;
    }
}
