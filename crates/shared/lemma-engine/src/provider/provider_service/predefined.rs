use chrono::Utc;
use uuid::Uuid;

use crate::model::Connector;
use crate::provider::provider_service::providers::ProviderRow;
use crate::provider::{ProviderError, ProviderService, ProviderSource, ProviderView, UpdatePredefinedInput, preset};

impl<C: Connector> ProviderService<C> {
    pub(super) async fn insert_missing_predefined(&self) -> Result<(), ProviderError> {
        let now = Utc::now();
        for preset in preset::CATALOG {
            sqlx::query(
                "INSERT INTO providers (id, api_format, source, identifier, name, base_url, api_key, api_path,
                 models_path, models, enabled, created_at) VALUES (?, ?, 'predefined', ?, '', '', '', '', '', '[]', 0, ?)
                 ON CONFLICT (source, identifier) DO NOTHING",
            )
            .bind(Uuid::new_v4())
            .bind(preset.default_api_format)
            .bind(preset.identifier)
            .bind(now)
            .execute(&self.db)
            .await?;
        }
        Ok(())
    }

    /// Clearing the key disables the provider, and enabling it with its saved key requires the key at
    /// write time, both in the same statement: a concurrent clear and enable cannot leave the
    /// provider enabled without a key.
    pub async fn update_predefined(
        &self,
        id: Uuid,
        input: UpdatePredefinedInput,
    ) -> Result<ProviderView, ProviderError> {
        let row = self.find_row(id).await?;
        let preset = preset::find(&row.identifier).filter(|_| row.source == ProviderSource::Predefined);
        let preset = preset.ok_or(ProviderError::NotFound)?;
        if input.default_api_format.is_some_and(|format| preset.base_url(format).is_none()) {
            return Err(ProviderError::ApiFormatInvalid);
        }
        let has_key = input.api_key.as_ref().map_or(!row.api_key.is_empty(), |key| !key.is_empty());
        if input.enabled.unwrap_or(row.enabled) && !has_key {
            return Err(ProviderError::KeyRequired);
        }
        if input.api_key.is_none() && input.enabled.is_none() && input.default_api_format.is_none() {
            return Ok(preset.view(self.view(row)?));
        }
        let enabling_saved_key = input.enabled == Some(true) && input.api_key.is_none();
        let (api_key, enabled) = self.credentials(input.api_key.as_deref(), input.enabled)?;
        let updated: Option<ProviderRow> = sqlx::query_as(
            "UPDATE providers
             SET api_key = COALESCE(?, api_key), enabled = COALESCE(?, enabled), api_format = COALESCE(?, api_format)
             WHERE id = ? AND source = 'predefined' AND (NOT ? OR api_key != '')
             RETURNING *",
        )
        .bind(api_key)
        .bind(enabled)
        .bind(input.default_api_format)
        .bind(id)
        .bind(enabling_saved_key)
        .fetch_optional(&self.db)
        .await?;
        let missing = if enabling_saved_key { ProviderError::KeyRequired } else { ProviderError::NotFound };
        Ok(preset.view(self.view(updated.ok_or(missing)?)?))
    }
}
