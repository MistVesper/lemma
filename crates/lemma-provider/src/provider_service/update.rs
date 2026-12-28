use std::mem;

use lemma_core::{ApiFormat, Field, FieldRule, FieldViolation};
use uuid::Uuid;

use crate::auth_store;
use crate::provider_error::ProviderError;
use crate::stored_provider::{ProviderSource, StoredProvider};
use crate::{preset, provider_model};

use super::input_rules::valid_base_url;
use super::provider_view::ProviderView;
use super::providers::{self, ProviderService};
use super::update_input::UpdateProviderInput;

impl ProviderService {
    /// Atomically updates a predefined or custom provider's configuration, switching to
    /// `api_format` before applying the other fields.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Invalid`] listing every rule the input broke, or only the
    /// `api_format` when the provider does not list it,
    /// [`ProviderError::ModelParamsInvalid`] for a parameter no client can produce,
    /// [`ProviderError::NotFound`] when no such provider exists,
    /// [`ProviderError::KeyRequired`] when enabling a predefined provider
    /// without a key, and [`ProviderError::Store`] when `providers.json` or
    /// `auth.db` cannot be written.
    pub async fn update(
        &self,
        id: Uuid,
        input: UpdateProviderInput,
    ) -> Result<ProviderView, ProviderError> {
        let mut transaction = self.begin().await;
        let credential_id = auth_store::provider_credential_id(id);
        let stored_key = transaction.credentials.secret(&credential_id);
        let provider = transaction.file.provider_mut(id)?;
        if let Some(api_format) = input.api_format {
            activate(provider, api_format)?;
        }
        let api_key = apply_update(provider, stored_key, input)?;
        let updated = providers::view(provider, api_key.clone()).ok_or(ProviderError::NotFound)?;
        transaction.set_secret(credential_id, api_key);
        transaction.commit().await?;
        Ok(updated)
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
        return Err(ProviderError::Invalid(vec![FieldViolation::new(
            Field::ProviderApiFormat,
            FieldRule::OutOfRange,
        )]));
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

/// Applies `input` to `current` and returns the API key the provider then has.
fn apply_update(
    current: &mut StoredProvider,
    stored_key: String,
    input: UpdateProviderInput,
) -> Result<String, ProviderError> {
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
    let api_key = input.api_key.unwrap_or(stored_key);
    let enabled = if clearing_key && input.enabled != Some(true) {
        false
    } else {
        input.enabled.unwrap_or(current.enabled)
    };
    if is_predefined && enabled && api_key.is_empty() {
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
    Ok(api_key)
}
