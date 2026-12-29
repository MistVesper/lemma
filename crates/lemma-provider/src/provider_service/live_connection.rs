use lemma_ai::Endpoint;
use lemma_core::{ApiFormat, TurnParams, WebSearchMode, parse_endpoint_id};

use crate::auth_store;
use crate::provider_error::ProviderError;
use crate::stored_provider::StoredEndpoint;

use super::provider_binding::ProviderBinding;
use super::providers::ProviderService;

/// The settings and API key of one endpoint.
pub(super) struct LiveEndpoint {
    pub(super) api_format: ApiFormat,
    pub(super) settings: StoredEndpoint,
    api_key: String,
}

impl ProviderService {
    /// Binds an endpoint for one turn, intersecting caller parameters with the
    /// selected model's capabilities and parameter specifications.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such endpoint exists and
    /// [`ProviderError::ModelNotFound`] when it does not list the model.
    pub async fn bind(
        &self,
        endpoint_id: &str,
        model: &str,
        web_search_mode: WebSearchMode,
        turn_params: &TurnParams,
    ) -> Result<ProviderBinding, ProviderError> {
        let endpoint = self.find_endpoint(endpoint_id).await?;
        let api_format = endpoint.api_format;
        let mut models = endpoint.settings.models.iter();
        let target = models
            .find(|entry| entry.id == model)
            .ok_or(ProviderError::ModelNotFound)?;
        let plan = target.resolve_turn(api_format, web_search_mode, turn_params);
        let context_window = target.context_window;
        Ok(ProviderBinding {
            adapter: self.client.connect(endpoint.into_connection()),
            api_format,
            context_window,
            plan,
        })
    }

    /// The endpoint of a built-in or custom provider, which may be disabled.
    pub(super) async fn find_endpoint(
        &self,
        endpoint_id: &str,
    ) -> Result<LiveEndpoint, ProviderError> {
        let (provider_id, api_format) =
            parse_endpoint_id(endpoint_id).ok_or(ProviderError::NotFound)?;
        let credentials = self.credentials.lock().await;
        let settings = self
            .settings
            .peek(|file| file.endpoint(provider_id, api_format))
            .ok_or(ProviderError::NotFound)?;
        Ok(LiveEndpoint {
            api_format,
            settings,
            api_key: credentials.secret(&auth_store::endpoint_credential_id(endpoint_id)),
        })
    }

    /// Fetches the live model list with an endpoint's base URL and key.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such endpoint exists and
    /// [`ProviderError::Fetch`] carrying the adapter's failure when the request fails.
    pub async fn fetch_models(&self, endpoint_id: &str) -> Result<Vec<String>, ProviderError> {
        let endpoint = self.find_endpoint(endpoint_id).await?;
        self.client
            .list_models(endpoint.into_connection())
            .await
            .map_err(|e| ProviderError::Fetch(e.failure))
    }
}

impl LiveEndpoint {
    pub(super) fn into_connection(self) -> Endpoint {
        Endpoint {
            api_format: self.api_format,
            api_key: self.api_key,
            base_url: self.settings.base_url,
            api_path: self.settings.api_path,
        }
    }
}
