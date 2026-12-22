use uuid::Uuid;

use lemma_core::{Connector, Endpoint, TurnParams, WebSearchMode};

use crate::provider::preset;
use crate::provider::provider_error::ProviderError;
use crate::provider::stored_provider::{ProviderSource, StoredProvider};

use super::provider_binding::ProviderBinding;
use super::providers::ProviderService;

impl<C: Connector> ProviderService<C> {
    /// Binds a provider for one turn, intersecting caller parameters with the
    /// selected model's capabilities and parameter specifications.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such provider or its predefined
    /// catalog entry exists, [`ProviderError::ModelNotFound`] when the provider
    /// does not list the model, and [`ProviderError::KeyUnreadable`] when opening
    /// the key fails.
    pub async fn bind(
        &self,
        id: Uuid,
        model: &str,
        web_search_mode: WebSearchMode,
        turn_params: &TurnParams,
    ) -> Result<ProviderBinding<C::Adapter>, ProviderError> {
        let provider = self.find_verified_provider(id).await?;
        let Some(target) = provider.models.iter().find(|entry| entry.id == model) else {
            return Err(ProviderError::ModelNotFound);
        };
        let plan = target.resolve_turn(provider.api_format, web_search_mode, turn_params);
        let endpoint = self.endpoint(&provider)?;
        Ok(ProviderBinding {
            adapter: self.connector.connect(endpoint),
            api_format: provider.api_format,
            context_window: target.context_window,
            plan,
        })
    }

    pub(super) async fn find_verified_provider(
        &self,
        id: Uuid,
    ) -> Result<StoredProvider, ProviderError> {
        self.settings
            .read(|settings| {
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
            })
            .await
    }

    pub(super) fn endpoint(&self, provider: &StoredProvider) -> Result<Endpoint, ProviderError> {
        Ok(Endpoint {
            api_format: provider.api_format,
            api_key: self.open_key(&provider.api_key)?,
            base_url: provider.base_url.clone(),
            api_path: provider.api_path.clone(),
            models_path: provider.models_path.clone(),
        })
    }

    /// Fetches the live model list using a stored provider's endpoint and key.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such provider exists,
    /// [`ProviderError::KeyUnreadable`] when opening the key fails, and
    /// [`ProviderError::Fetch`] carrying the adapter's failure when the endpoint
    /// request fails.
    pub async fn fetch_models(&self, id: Uuid) -> Result<Vec<String>, ProviderError> {
        let provider = self.find_verified_provider(id).await?;
        let endpoint = self.endpoint(&provider)?;
        self.connector
            .list_models(endpoint)
            .await
            .map_err(|e| ProviderError::Fetch(e.failure))
    }
}
