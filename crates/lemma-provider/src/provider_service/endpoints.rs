use lemma_core::{ApiFormat, parse_endpoint_id};

use crate::auth_store;
use crate::provider_error::ProviderError;
use crate::stored_provider::StoredEndpoint;
use crate::{preset, provider_model};

use super::input_rules::valid_base_url;
use super::provider_view::ProviderView;
use super::providers::ProviderService;
use super::update_endpoint_input::UpdateEndpointInput;

impl ProviderService {
    /// Atomically updates one endpoint of a built-in or custom provider.
    ///
    /// Clearing the API key of a built-in endpoint disables it, while a custom endpoint may be
    /// enabled without a key.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Invalid`] listing every rule the input broke,
    /// [`ProviderError::ModelParamsInvalid`] for a capability or parameter no client can produce,
    /// [`ProviderError::NotFound`] when no such endpoint exists,
    /// [`ProviderError::KeyRequired`] when enabling a built-in endpoint
    /// without a key, and [`ProviderError::Store`] when `providers.json` or
    /// `auth.db` cannot be written.
    pub async fn update_endpoint(
        &self,
        endpoint_id: &str,
        input: UpdateEndpointInput,
    ) -> Result<ProviderView, ProviderError> {
        let (provider_id, api_format) =
            parse_endpoint_id(endpoint_id).ok_or(ProviderError::NotFound)?;
        let credential_id = auth_store::endpoint_credential_id(endpoint_id);
        let mut transaction = self.begin().await;
        let stored_key = transaction.credentials.secret(&credential_id);
        let endpoint = transaction
            .file
            .provider_mut(provider_id)?
            .endpoints
            .get_mut(&api_format)
            .ok_or(ProviderError::NotFound)?;
        let key_required = preset::find(provider_id).is_some();
        let api_key = apply_update(endpoint, api_format, key_required, stored_key, input)?;
        transaction.set_secret(credential_id, api_key);
        transaction.commit_view(provider_id).await
    }

    /// Adds a disabled endpoint without models or an API key to a custom provider.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such custom provider exists,
    /// [`ProviderError::EndpointExists`] when it already serves `api_format`,
    /// [`ProviderError::Invalid`] when `base_url` broke a rule, and [`ProviderError::Store`] when
    /// `providers.json` cannot be written.
    pub async fn add_endpoint(
        &self,
        provider_id: &str,
        api_format: ApiFormat,
        base_url: &str,
    ) -> Result<ProviderView, ProviderError> {
        let mut transaction = self.begin().await;
        let endpoints = &mut transaction.file.custom_mut(provider_id)?.endpoints;
        if endpoints.contains_key(&api_format) {
            return Err(ProviderError::EndpointExists);
        }
        let base_url =
            valid_base_url(base_url).map_err(|broken| ProviderError::Invalid(vec![broken]))?;
        endpoints.insert(
            api_format,
            StoredEndpoint {
                enabled: false,
                base_url: base_url.to_owned(),
                api_path: String::new(),
                models: Vec::new(),
            },
        );
        transaction.commit_view(provider_id).await
    }

    /// Removes an endpoint of a custom provider and its API key.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no custom provider has such an endpoint,
    /// [`ProviderError::LastEndpoint`] when the provider has no other, and
    /// [`ProviderError::Store`] when `providers.json` or `auth.db` cannot be written.
    pub async fn remove_endpoint(&self, endpoint_id: &str) -> Result<ProviderView, ProviderError> {
        let (provider_id, api_format) =
            parse_endpoint_id(endpoint_id).ok_or(ProviderError::NotFound)?;
        let mut transaction = self.begin().await;
        let endpoints = &mut transaction.file.custom_mut(provider_id)?.endpoints;
        if !endpoints.contains_key(&api_format) {
            return Err(ProviderError::NotFound);
        }
        if endpoints.len() == 1 {
            return Err(ProviderError::LastEndpoint);
        }
        endpoints.remove(&api_format);
        let credential_id = auth_store::endpoint_credential_id(endpoint_id);
        transaction.set_secret(credential_id, String::new());
        transaction.commit_view(provider_id).await
    }
}

/// Applies `input` to `endpoint` and returns the API key the endpoint then has.
fn apply_update(
    endpoint: &mut StoredEndpoint,
    api_format: ApiFormat,
    key_required: bool,
    stored_key: String,
    input: UpdateEndpointInput,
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
            let validated = provider_model::validate_models(list, api_format)?;
            violations.extend(validated.violations);
            Some(validated.models)
        }
        None => None,
    };
    if !violations.is_empty() {
        return Err(ProviderError::Invalid(violations));
    }
    let clearing_key = key_required && input.api_key.as_deref() == Some("");
    let api_key = input.api_key.unwrap_or(stored_key);
    let enabled = input.enabled.unwrap_or(endpoint.enabled && !clearing_key);
    if key_required && enabled && api_key.is_empty() {
        return Err(ProviderError::KeyRequired);
    }
    endpoint.enabled = enabled;
    if let Some(base_url) = base_url {
        base_url.clone_into(&mut endpoint.base_url);
    }
    if let Some(api_path) = input.api_path {
        api_path.trim().clone_into(&mut endpoint.api_path);
    }
    if let Some(models) = models {
        endpoint.models = models;
    }
    Ok(api_key)
}
