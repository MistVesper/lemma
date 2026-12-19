use sqlx::types::Json;
use uuid::Uuid;

use lemma_core::Connector;

use crate::provider::preset;
use crate::provider::provider_error::ProviderError;
use crate::provider::provider_model;
use crate::provider::provider_row::{ProviderSettingsTuple, ProviderSource};

use super::input_rules::valid_base_url;
use super::provider_view::ProviderView;
use super::providers::ProviderService;
use super::update_input::UpdateProviderInput;

impl<C: Connector> ProviderService<C> {
    /// Atomically updates a predefined or custom provider's configuration inside
    /// a `BEGIN IMMEDIATE` transaction.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Invalid`] listing every rule the input broke,
    /// [`ProviderError::ModelParamsInvalid`] for a parameter no client can produce,
    /// [`ProviderError::NotFound`] when no such provider exists,
    /// [`ProviderError::KeyRequired`] when enabling a predefined provider
    /// without a key, [`ProviderError::Seal`] when sealing a key fails,
    /// [`ProviderError::KeyUnreadable`] when opening a stored key fails, and
    /// [`ProviderError::Store`] when the database fails.
    pub async fn update(
        &self,
        id: Uuid,
        input: UpdateProviderInput,
    ) -> Result<ProviderView, ProviderError> {
        let mut tx = self.db.begin_with("BEGIN IMMEDIATE").await?;
        let current = Self::find_row_with(&mut *tx, id).await?;
        let mut violations = Vec::new();
        let base_url = input.base_url.as_deref().map(|raw| {
            valid_base_url(raw).unwrap_or_else(|violation| {
                violations.push(violation);
                ""
            })
        });
        let models = match input.models {
            Some(list) => {
                let validated = provider_model::validate_models(list, current.api_format)?;
                violations.extend(validated.violations);
                Some(Json(validated.models))
            }
            None => None,
        };
        if !violations.is_empty() {
            return Err(ProviderError::Invalid(violations));
        }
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
        let settings = sqlx::query_as::<_, ProviderSettingsTuple>(
            "UPDATE providers
             SET name = COALESCE(?, name),
                 base_url = COALESCE(?, base_url),
                 api_key = COALESCE(?, api_key),
                 api_path = COALESCE(?, api_path),
                 models_path = COALESCE(?, models_path),
                 models = COALESCE(?, models),
                 enabled = COALESCE(?, enabled)
             WHERE id = ?
             RETURNING name, base_url, api_key, api_path, models_path, models, enabled",
        )
        .bind(name)
        .bind(base_url)
        .bind(api_key)
        .bind(api_path)
        .bind(models_path)
        .bind(models)
        .bind(enabled)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or(ProviderError::NotFound)?;
        tx.commit().await?;
        self.view(&current.with_settings(settings))?
            .ok_or(ProviderError::NotFound)
    }
}
