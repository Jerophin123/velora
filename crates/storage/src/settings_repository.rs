use async_trait::async_trait;
use velora_settings::{SettingsEntry, SettingsRepository, SettingsRepositoryError};

use crate::Database;

#[derive(Debug, Clone)]
pub struct SqliteSettingsRepository {
    database: Database,
}

impl SqliteSettingsRepository {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl SettingsRepository for SqliteSettingsRepository {
    async fn load(&self) -> Result<Vec<SettingsEntry>, SettingsRepositoryError> {
        let rows: Vec<(String, String)> =
            sqlx::query_as("SELECT key, value FROM app_preferences ORDER BY key")
                .fetch_all(self.database.reader())
                .await
                .map_err(SettingsRepositoryError::new)?;
        rows.into_iter()
            .map(|(key, value)| Ok((key, serde_json::from_str(&value)?)))
            .collect::<Result<_, serde_json::Error>>()
            .map_err(SettingsRepositoryError::new)
    }

    async fn save(&self, entries: &[SettingsEntry]) -> Result<(), SettingsRepositoryError> {
        let save = async {
            let mut transaction = self.database.writer().begin().await?;
            for (key, value) in entries {
                sqlx::query(
                    "INSERT INTO app_preferences (key, value) VALUES (?1, ?2)
                     ON CONFLICT (key) DO UPDATE SET
                         value = excluded.value,
                         updated_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now')",
                )
                .bind(key)
                .bind(value.to_string())
                .execute(&mut *transaction)
                .await?;
            }
            transaction.commit().await
        };
        save.await.map_err(SettingsRepositoryError::new)
    }

    async fn clear(&self) -> Result<(), SettingsRepositoryError> {
        sqlx::query("DELETE FROM app_preferences")
            .execute(self.database.writer())
            .await
            .map(drop)
            .map_err(SettingsRepositoryError::new)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[tokio::test]
    async fn saves_atomically_updates_and_clears() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("velora.sqlite3")).await.unwrap();
        let repository = SqliteSettingsRepository::new(db.clone());

        repository.save(&[("theme".into(), json!("dark"))]).await.unwrap();
        repository.save(&[("theme".into(), json!("light"))]).await.unwrap();
        assert_eq!(repository.load().await.unwrap(), [("theme".to_owned(), json!("light"))]);

        // The empty key violates a constraint, so the valid entry must roll back with it.
        let mixed = [("density".into(), json!("compact")), (String::new(), json!(1))];
        assert!(repository.save(&mixed).await.is_err());
        assert_eq!(repository.load().await.unwrap().len(), 1);

        repository.clear().await.unwrap();
        assert!(repository.load().await.unwrap().is_empty());
        db.close().await;
    }
}
