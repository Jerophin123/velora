use async_trait::async_trait;

/// One persisted setting: field name and JSON value.
pub type SettingsEntry = (String, serde_json::Value);

#[derive(Debug, thiserror::Error)]
#[error("settings storage failed")]
pub struct SettingsRepositoryError(#[source] Box<dyn std::error::Error + Send + Sync>);

impl SettingsRepositoryError {
    pub fn new(source: impl std::error::Error + Send + Sync + 'static) -> Self {
        Self(Box::new(source))
    }
}

/// Port implemented by the storage layer.
#[async_trait]
pub trait SettingsRepository: Send + Sync {
    async fn load(&self) -> Result<Vec<SettingsEntry>, SettingsRepositoryError>;
    /// Writes every entry or none of them.
    async fn save(&self, entries: &[SettingsEntry]) -> Result<(), SettingsRepositoryError>;
    async fn clear(&self) -> Result<(), SettingsRepositoryError>;
}
