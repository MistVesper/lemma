use std::mem;

use uuid::Uuid;

use lemma_core::{ApiFormat, Connector, ParamValidationError, ParamViolation};

use crate::provider::preset;
use crate::provider::provider_error::ProviderError;
use crate::provider::provider_model;
use crate::provider::stored_provider::{ProviderSource, StoredProvider};

use super::input_rules::valid_base_url;
use super::provider_view::ProviderView;
use super::providers::{self, ProviderService};
use super::update_input::UpdateProviderInput;

impl<C: Connector> ProviderService<C> {
    /// Atomically updates a predefined or custom provider's configuration, switching to
    /// `api_format` before applying the other fields.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Invalid`] listing every rule the input broke,
    /// [`ProviderError::ModelParamsInvalid`] for a parameter no client can produce
    /// or an `api_format` the provider does not list,
    /// [`ProviderError::NotFound`] when no such provider exists,
    /// [`ProviderError::KeyRequired`] when enabling a predefined provider
    /// without a key, and [`ProviderError::Store`] when `providers.json` cannot
    /// be written.
    pub async fn update(
        &self,
        id: Uuid,
        input: UpdateProviderInput,
    ) -> Result<ProviderView, ProviderError> {
        let updated = self
            .settings
            .update(|settings| {
                let provider = settings.provider_mut(id)?;
                if let Some(api_format) = input.api_format {
                    activate(provider, api_format)?;
                }
                apply_update(provider, input)?;
                Ok::<_, ProviderError>(provider.clone())
            })
            .await?;
        providers::view(&updated).ok_or(ProviderError::NotFound)
    }
}

/// Makes `api_format` the active one and keeps the settings of the format it replaces.
fn activate(provider: &mut StoredProvider, api_format: ApiFormat) -> Result<(), ProviderError> {
    if provider.active.api_format == api_format {
        return Ok(());
    }
    let supported = match provider.source {
        ProviderSource::Custom => None,
        ProviderSource::Predefined => preset::find(&provider.identifier)
            .ok_or(ProviderError::NotFound)?
            .format(api_format),
    };
    let Some(format) = supported else {
        return Err(ProviderError::ModelParamsInvalid(ParamValidationError {
            key: "api_format".to_owned(),
            reason: "the provider does not support this API format",
            violation: ParamViolation::Unsupported,
        }));
    };
    let stored = provider
        .inactive
        .iter()
        .position(|format| format.api_format == api_format);
    let next = match stored {
        Some(index) => provider.inactive.remove(index),
        None => format.to_stored(),
    };
    let previous = mem::replace(&mut provider.active, next);
    provider.inactive.push(previous);
    Ok(())
}

fn apply_update(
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
            let validated = provider_model::validate_models(list, current.active.api_format)?;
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
    if let Some(key) = input.api_key {
        current.api_key = key;
    }
    if let Some(name) = name {
        current.name = name;
    }
    current.enabled = enabled;
    let active = &mut current.active;
    if let Some(base_url) = base_url {
        base_url.clone_into(&mut active.base_url);
    }
    if let Some(api_path) = input.api_path {
        api_path.trim().clone_into(&mut active.api_path);
    }
    if let Some(models_path) = input.models_path {
        models_path.trim().clone_into(&mut active.models_path);
    }
    if let Some(models) = models {
        active.models = models;
    }
    Ok(())
}
