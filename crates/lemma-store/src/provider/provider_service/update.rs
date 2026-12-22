use uuid::Uuid;

use lemma_core::Connector;

use crate::provider::preset;
use crate::provider::provider_error::ProviderError;
use crate::provider::provider_model;
use crate::provider::stored_provider::{ProviderSource, StoredProvider};

use super::input_rules::valid_base_url;
use super::provider_view::ProviderView;
use super::providers::ProviderService;
use super::update_input::UpdateProviderInput;

impl<C: Connector> ProviderService<C> {
    /// Atomically updates a predefined or custom provider's configuration.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Invalid`] listing every rule the input broke,
    /// [`ProviderError::ModelParamsInvalid`] for a parameter no client can produce,
    /// [`ProviderError::NotFound`] when no such provider exists,
    /// [`ProviderError::KeyRequired`] when enabling a predefined provider
    /// without a key, [`ProviderError::Seal`] when sealing a key fails,
    /// [`ProviderError::KeyUnreadable`] when opening a stored key fails, and
    /// [`ProviderError::Store`] when `providers.json` cannot be written.
    pub async fn update(
        &self,
        id: Uuid,
        input: UpdateProviderInput,
    ) -> Result<ProviderView, ProviderError> {
        let updated = self
            .settings
            .update(|settings| {
                let provider = settings.provider_mut(id)?;
                self.apply_update(provider, input)?;
                Ok::<_, ProviderError>(provider.clone())
            })
            .await?;
        self.view(&updated)?.ok_or(ProviderError::NotFound)
    }

    fn apply_update(
        &self,
        current: &mut StoredProvider,
        input: UpdateProviderInput,
    ) -> Result<(), ProviderError> {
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
                Some(validated.models)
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
        let enabled = if clearing_key && input.enabled != Some(true) {
            false
        } else {
            input.enabled.unwrap_or(current.enabled)
        };
        if is_predefined && enabled && !has_key {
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
        if let Some(key) = input.api_key.as_deref() {
            current.api_key = self.seal_key(key)?;
        }
        if let Some(name) = name {
            current.name = name;
        }
        if let Some(base_url) = base_url {
            base_url.clone_into(&mut current.base_url);
        }
        if let Some(api_path) = input.api_path {
            api_path.trim().clone_into(&mut current.api_path);
        }
        if let Some(models_path) = input.models_path {
            models_path.trim().clone_into(&mut current.models_path);
        }
        if let Some(models) = models {
            current.models = models;
        }
        current.enabled = enabled;
        Ok(())
    }
}
