use std::sync::Arc;

use tokio::sync::Mutex;
use velora_settings::{
    AppSettings, SettingsPatch, SettingsRepository, SettingsRepositoryError,
    SettingsValidationError,
};

#[derive(Debug, thiserror::Error)]
pub enum SettingsServiceError {
    #[error(transparent)]
    Validation(#[from] SettingsValidationError),
    #[error(transparent)]
    Storage(#[from] SettingsRepositoryError),
}

pub struct SettingsService {
    repository: Arc<dyn SettingsRepository>,
    /// Serialises changes so each caller gets back the state its own change produced.
    changes: Mutex<()>,
}

impl SettingsService {
    pub fn new(repository: Arc<dyn SettingsRepository>) -> Self {
        Self { repository, changes: Mutex::new(()) }
    }

    pub async fn get(&self) -> Result<AppSettings, SettingsServiceError> {
        let (settings, ignored) = AppSettings::from_entries(self.repository.load().await?);
        if !ignored.is_empty() {
            tracing::warn!(keys = ?ignored, "ignored unreadable settings; using defaults");
        }
        Ok(settings)
    }

    pub async fn update(&self, patch: SettingsPatch) -> Result<AppSettings, SettingsServiceError> {
        patch.validate()?;
        let entries = patch.to_entries().map_err(SettingsRepositoryError::new)?;
        let _guard = self.changes.lock().await;
        self.repository.save(&entries).await?;
        self.get().await
    }

    /// Back to the defaults. A finished setup stays finished.
    pub async fn reset(&self) -> Result<AppSettings, SettingsServiceError> {
        let _guard = self.changes.lock().await;
        let setup =
            SettingsPatch { setup_step: Some(self.get().await?.setup_step), ..Default::default() };
        self.repository.clear().await?;
        self.repository.save(&setup.to_entries().map_err(SettingsRepositoryError::new)?).await?;
        self.get().await
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use async_trait::async_trait;
    use velora_settings::{SettingsEntry, SetupStep, ThemePreference};

    use super::*;

    #[derive(Default)]
    struct InMemory(Mutex<BTreeMap<String, serde_json::Value>>);

    #[async_trait]
    impl SettingsRepository for InMemory {
        async fn load(&self) -> Result<Vec<SettingsEntry>, SettingsRepositoryError> {
            Ok(self.0.lock().await.clone().into_iter().collect())
        }
        async fn save(&self, entries: &[SettingsEntry]) -> Result<(), SettingsRepositoryError> {
            self.0.lock().await.extend(entries.iter().cloned());
            Ok(())
        }
        async fn clear(&self) -> Result<(), SettingsRepositoryError> {
            self.0.lock().await.clear();
            Ok(())
        }
    }

    #[tokio::test]
    async fn updates_merge_and_reset_restores_defaults() {
        let service = SettingsService::new(Arc::new(InMemory::default()));
        assert_eq!(service.get().await.unwrap(), AppSettings::default());

        let theme = SettingsPatch {
            theme: Some(ThemePreference::Dark),
            setup_step: Some(SetupStep::Done),
            ..Default::default()
        };
        service.update(theme).await.unwrap();
        let width = SettingsPatch { message_list_width: Some(420), ..Default::default() };
        let settings = service.update(width).await.unwrap();
        assert_eq!(settings.theme, ThemePreference::Dark);
        assert_eq!(settings.message_list_width, 420);

        let expected = AppSettings { setup_step: SetupStep::Done, ..Default::default() };
        assert_eq!(service.reset().await.unwrap(), expected);
    }

    #[tokio::test]
    async fn an_invalid_patch_stores_nothing() {
        let repository = Arc::new(InMemory::default());
        let service = SettingsService::new(repository.clone());
        let patch = SettingsPatch {
            theme: Some(ThemePreference::Dark),
            message_list_width: Some(1),
            ..Default::default()
        };
        assert!(matches!(service.update(patch).await, Err(SettingsServiceError::Validation(_))));
        assert!(repository.0.lock().await.is_empty());
    }
}
