use chrono::Utc;
use sqlx::types::Json;
use uuid::Uuid;

use lemma_core::Connector;

use crate::provider::preset;
use crate::provider::provider_error::ProviderError;
use crate::provider::provider_row::{ProviderSettingsTuple, ProviderSource};

use super::provider_view::ProviderView;
use super::providers::ProviderService;

impl<C: Connector> ProviderService<C> {
    /// Seeds missing predefined model providers and built-in web providers in
    /// one immediate write transaction.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Store`] when the database fails.
    pub async fn seed_defaults(&self) -> Result<(), ProviderError> {
        let mut tx = self.db.begin_with("BEGIN IMMEDIATE").await?;
        let now = Utc::now();
        for preset in preset::catalog() {
            let models = preset.default_models();
            sqlx::query(
                "INSERT INTO providers (
                     id, api_format, source, identifier, name, base_url,
                     api_key, api_path, models_path, models, enabled, created_at
                 )
                 VALUES (?, ?, 'predefined', ?, ?, ?, '', '', '', ?, 0, ?)
                 ON CONFLICT (source, identifier) DO NOTHING",
            )
            .bind(Uuid::new_v4())
            .bind(preset.api_format.as_str())
            .bind(preset.identifier)
            .bind(preset.name)
            .bind(preset.base_url)
            .bind(Json(&models))
            .bind(now)
            .execute(&mut *tx)
            .await?;
        }
        super::web::seed_missing_web(&mut tx, now).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Restores a predefined provider's name, endpoints, and models to built-in
    /// defaults while preserving its stored API key and enabled state.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such predefined provider exists,
    /// [`ProviderError::KeyUnreadable`] when opening the stored key fails, and
    /// [`ProviderError::Store`] when the database fails.
    pub async fn reset(&self, id: Uuid) -> Result<ProviderView, ProviderError> {
        let mut tx = self.db.begin_with("BEGIN IMMEDIATE").await?;
        let current = Self::find_row_with(&mut *tx, id).await?;
        if current.source != ProviderSource::Predefined {
            return Err(ProviderError::NotFound);
        }
        let preset = preset::find(&current.identifier).ok_or(ProviderError::NotFound)?;
        let models = preset.default_models();
        let settings = sqlx::query_as::<_, ProviderSettingsTuple>(
            "UPDATE providers
             SET name = ?,
                 base_url = ?,
                 api_path = '',
                 models_path = '',
                 models = ?
             WHERE id = ? AND source = 'predefined'
             RETURNING name, base_url, api_key, api_path, models_path, models, enabled",
        )
        .bind(preset.name)
        .bind(preset.base_url)
        .bind(Json(&models))
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ProviderError::NotFound)?;
        tx.commit().await?;
        self.view(&current.with_settings(settings))?
            .ok_or(ProviderError::NotFound)
    }
}
