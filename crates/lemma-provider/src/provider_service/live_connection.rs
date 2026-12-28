use lemma_ai::Endpoint;
use lemma_core::{TurnParams, WebSearchMode};
use uuid::Uuid;

use crate::auth_store;
use crate::preset;
use crate::provider_error::ProviderError;
use crate::stored_provider::{ProviderSource, StoredProvider};

use super::provider_binding::ProviderBinding;
use super::providers::ProviderService;

impl ProviderService {
    /// Binds a provider for one turn, intersecting caller parameters with the
    /// selected model's capabilities and parameter specifications.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such provider or its predefined
    /// catalog entry exists and [`ProviderError::ModelNotFound`] when the
    /// provider does not list the model.
    pub async fn bind(
        &self,
        id: Uuid,
        model: &str,
        web_search_mode: WebSearchMode,
        turn_params: &TurnParams,
    ) -> Result<ProviderBinding, ProviderError> {
        let (provider, api_key) = self.find_verified_provider(id).await?;
        let active = &provider.active;
        let Some(target) = active.models.iter().find(|entry| entry.id == model) else {
            return Err(ProviderError::ModelNotFound);
        };
        let plan = target.resolve_turn(active.api_format, web_search_mode, turn_params);
        Ok(ProviderBinding {
            adapter: self.client.connect(endpoint(&provider, api_key)),
            api_format: active.api_format,
            context_window: target.context_window,
            plan,
        })
    }

    /// The stored provider with its API key.
    pub(super) async fn find_verified_provider(
        &self,
        id: Uuid,
    ) -> Result<(StoredProvider, String), ProviderError> {
        let credentials = self.credentials.lock().await;
        let provider = self.settings.peek(|settings| {
            settings
                .providers
                .iter()
                .find(|provider| provider.id == id)
                .filter(|provider| {
                    provider.source == ProviderSource::Custom
                        || preset::find(&provider.identifier).is_some()
                })
                .cloned()
                .ok_or(ProviderError::NotFound)
        })?;
        let api_key = credentials.secret(&auth_store::provider_credential_id(id));
        Ok((provider, api_key))
    }

    /// Fetches the live model list using a stored provider's endpoint and key.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such provider exists and
    /// [`ProviderError::Fetch`] carrying the adapter's failure when the endpoint
    /// request fails.
    pub async fn fetch_models(&self, id: Uuid) -> Result<Vec<String>, ProviderError> {
        let (provider, api_key) = self.find_verified_provider(id).await?;
        self.client
            .list_models(endpoint(&provider, api_key))
            .await
            .map_err(|e| ProviderError::Fetch(e.failure))
    }
}

pub(super) fn endpoint(provider: &StoredProvider, api_key: String) -> Endpoint {
    let active = &provider.active;
    Endpoint {
        api_format: active.api_format,
        api_key,
        base_url: active.base_url.clone(),
        api_path: active.api_path.clone(),
        models_path: active.models_path.clone(),
    }
}
