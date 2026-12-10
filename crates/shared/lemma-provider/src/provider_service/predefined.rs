use chrono::Utc;
use sqlx::types::Json;
use uuid::Uuid;

use lemma_model::Connector;

use crate::preset;
use crate::provider_error::ProviderError;
use crate::provider_row::{self, ProviderSource, ProviderTuple};

use super::provider_view::ProviderView;
use super::providers::ProviderService;

impl<C: Connector> ProviderService<C> {
    pub(super) async fn insert_missing_predefined(&self) -> Result<(), ProviderError> {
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
            .execute(&self.db)
            .await?;
        }
        Ok(())
    }

    /// Restores a predefined provider's name, endpoints, and models to built-in
    /// defaults while preserving its stored API key and enabled state.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such predefined provider exists,
    /// [`ProviderError::Crypto`] when opening the stored key fails, and
    /// [`ProviderError::Store`] when the database fails.
    pub async fn reset(&self, id: Uuid) -> Result<ProviderView, ProviderError> {
        let current = self.find_row(id).await?;
        if current.source != ProviderSource::Predefined {
            return Err(ProviderError::NotFound);
        }
        let preset = preset::find(&current.identifier).ok_or(ProviderError::NotFound)?;
        let models = preset.default_models();
        let updated = sqlx::query_as::<_, ProviderTuple>(
            "UPDATE providers
             SET name = ?,
                 base_url = ?,
                 api_path = '',
                 models_path = '',
                 models = ?
             WHERE id = ? AND source = 'predefined'
             RETURNING id, api_format, source, identifier, name, base_url,
                       api_key, api_path, models_path, models, enabled",
        )
        .bind(preset.name)
        .bind(preset.base_url)
        .bind(Json(&models))
        .bind(id)
        .fetch_optional(&self.db)
        .await?
        .map(provider_row::from_tuple)
        .transpose()?
        .ok_or(ProviderError::NotFound)?;
        self.view(&updated)?.ok_or(ProviderError::NotFound)
    }
}
