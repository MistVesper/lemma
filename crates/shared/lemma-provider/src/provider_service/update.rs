use sqlx::types::Json;
use uuid::Uuid;

use lemma_model::Connector;

use crate::preset;
use crate::provider_error::ProviderError;
use crate::provider_row::{self, ProviderSource, ProviderTuple};

use super::provider_view::ProviderView;
use super::providers::{ProviderService, normalize_models, valid_base_url};
use super::update_input::UpdateProviderInput;

impl<C: Connector> ProviderService<C> {
    /// Updates a predefined or custom provider's configuration.
    ///
    /// For predefined providers, enabling requires a saved API key and clearing
    /// the key disables the provider atomically.
    ///
    /// # Errors
    ///
    /// [`ProviderError::FieldsRequired`] for an empty base URL,
    /// [`ProviderError::BaseUrlInvalid`] for a base URL outside `http://` or
    /// `https://`, [`ProviderError::NotFound`] when no such provider exists,
    /// [`ProviderError::KeyRequired`] when enabling a predefined provider
    /// without a key, [`ProviderError::Crypto`] when sealing or opening a key
    /// fails, and [`ProviderError::Store`] when the database fails.
    pub async fn update(
        &self,
        id: Uuid,
        input: UpdateProviderInput,
    ) -> Result<ProviderView, ProviderError> {
        let current = self.find_row(id).await?;
        let fallback_name = match current.source {
            ProviderSource::Custom => current.identifier.as_str(),
            ProviderSource::Predefined => {
                preset::find(&current.identifier)
                    .ok_or(ProviderError::NotFound)?
                    .name
            }
        };
        let is_predefined = current.source == ProviderSource::Predefined;
        let clearing_key = is_predefined && input.api_key.as_deref() == Some("");
        let has_key = input
            .api_key
            .as_ref()
            .map_or(!current.api_key.is_empty(), |key| !key.is_empty());
        let resulting_enabled = if clearing_key && input.enabled != Some(true) {
            false
        } else {
            input.enabled.unwrap_or(current.enabled)
        };
        if is_predefined && resulting_enabled && !has_key {
            return Err(ProviderError::KeyRequired);
        }
        let name = input.name.map(|s| {
            let trimmed = s.trim();
            if trimmed.is_empty() {
                fallback_name.to_owned()
            } else {
                trimmed.to_owned()
            }
        });
        let base_url = input.base_url.as_deref().map(valid_base_url).transpose()?;
        let enabling_saved_key =
            is_predefined && input.enabled == Some(true) && input.api_key.is_none();
        let api_key = match input.api_key.as_deref() {
            Some(key) => Some(self.seal_key(key)?),
            None => None,
        };
        let enabled = if clearing_key {
            Some(false)
        } else {
            input.enabled
        };
        let api_path = input.api_path.map(|s| s.trim().to_owned());
        let models_path = input.models_path.map(|s| s.trim().to_owned());
        let models = input
            .models
            .map(|list| Json(normalize_models(list, current.api_format)));
        let missing_error = if enabling_saved_key {
            ProviderError::KeyRequired
        } else {
            ProviderError::NotFound
        };
        let updated = sqlx::query_as::<_, ProviderTuple>(
            "UPDATE providers
             SET name = COALESCE(?, name),
                 base_url = COALESCE(?, base_url),
                 api_key = COALESCE(?, api_key),
                 api_path = COALESCE(?, api_path),
                 models_path = COALESCE(?, models_path),
                 models = COALESCE(?, models),
                 enabled = COALESCE(?, enabled)
             WHERE id = ? AND (NOT ? OR api_key != '')
             RETURNING id, api_format, source, identifier, name, base_url,
                       api_key, api_path, models_path, models, enabled",
        )
        .bind(name)
        .bind(base_url)
        .bind(api_key)
        .bind(api_path)
        .bind(models_path)
        .bind(models)
        .bind(enabled)
        .bind(id)
        .bind(enabling_saved_key)
        .fetch_optional(&self.db)
        .await?
        .map(provider_row::from_tuple)
        .transpose()?
        .ok_or(missing_error)?;
        self.view(&updated)?.ok_or(ProviderError::NotFound)
    }
}
