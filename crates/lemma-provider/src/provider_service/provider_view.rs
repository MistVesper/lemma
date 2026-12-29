use lemma_core::{ApiFormat, format_endpoint_id};

use crate::auth_store::{self, AuthStore};
use crate::preset::{self, PredefinedProvider};
use crate::provider_file::ProviderFile;
use crate::provider_model::ProviderModel;
use crate::stored_provider::{StoredEndpoint, StoredProvider};

/// Unified view of a built-in or custom provider.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderView {
    /// Provider id, unique among built-in and custom providers and immutable.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Whether the provider is compiled into Lemma.
    pub builtin: bool,
    /// Whether a built-in provider has an entry in `providers.json` or an API key; always `false`
    /// for a custom provider.
    pub resettable: bool,
    /// Endpoints in the canonical order of [`ApiFormat`].
    pub endpoints: Vec<ProviderEndpointView>,
}

/// One endpoint of a [`ProviderView`].
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderEndpointView {
    /// Endpoint id, `<provider id>:<API format>`.
    pub id: String,
    /// API format.
    pub api_format: ApiFormat,
    /// Whether the models are selectable.
    pub enabled: bool,
    /// API base URL.
    pub base_url: String,
    /// Generation endpoint path override.
    pub api_path: String,
    /// Plaintext API key; empty when unset.
    pub api_key: String,
    /// Configured models and their features.
    pub models: Vec<ProviderModel>,
}

impl ProviderView {
    pub(super) fn find(file: &ProviderFile, credentials: &AuthStore, id: &str) -> Option<Self> {
        match preset::find(id) {
            Some(preset) => Some(Self::builtin(preset, file, credentials)),
            None => Some(Self::custom(file.provider(id)?.clone(), credentials)),
        }
    }

    pub(super) fn builtin(
        preset: &PredefinedProvider,
        file: &ProviderFile,
        credentials: &AuthStore,
    ) -> Self {
        let stored = file.provider(preset.id);
        let has_key = || {
            ApiFormat::ALL
                .into_iter()
                .any(|api_format| !api_key(credentials, preset.id, api_format).is_empty())
        };
        Self {
            builtin: true,
            resettable: stored.is_some() || has_key(),
            ..Self::custom(preset.merged(stored), credentials)
        }
    }

    pub(super) fn custom(provider: StoredProvider, credentials: &AuthStore) -> Self {
        let StoredProvider {
            id,
            name,
            endpoints,
        } = provider;
        let endpoints = endpoints
            .into_iter()
            .map(|(api_format, endpoint)| endpoint_view(&id, api_format, endpoint, credentials))
            .collect();
        Self {
            id,
            name,
            builtin: false,
            resettable: false,
            endpoints,
        }
    }
}

fn endpoint_view(
    provider_id: &str,
    api_format: ApiFormat,
    endpoint: StoredEndpoint,
    credentials: &AuthStore,
) -> ProviderEndpointView {
    ProviderEndpointView {
        id: format_endpoint_id(provider_id, api_format),
        api_format,
        enabled: endpoint.enabled,
        base_url: endpoint.base_url,
        api_path: endpoint.api_path,
        api_key: api_key(credentials, provider_id, api_format),
        models: endpoint.models,
    }
}

fn api_key(credentials: &AuthStore, provider_id: &str, api_format: ApiFormat) -> String {
    let endpoint_id = format_endpoint_id(provider_id, api_format);
    credentials.secret(&auth_store::endpoint_credential_id(&endpoint_id))
}
