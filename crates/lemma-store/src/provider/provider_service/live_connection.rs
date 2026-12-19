use uuid::Uuid;

use lemma_core::{Connector, Endpoint, TurnParams, WebSearchMode};

use crate::provider::preset;
use crate::provider::provider_error::ProviderError;
use crate::provider::provider_model::ProviderModel;
use crate::provider::provider_row::{ProviderRow, ProviderSource};

use super::provider_binding::ProviderBinding;
use super::providers::ProviderService;

impl<C: Connector> ProviderService<C> {
    /// Binds a provider for one turn, intersecting caller parameters with the
    /// selected model's capabilities and parameter specifications.
    ///
    /// A model absent from the provider's list falls back to [`ProviderModel::simple`].
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such provider or its predefined
    /// catalog entry exists, [`ProviderError::KeyUnreadable`] when opening the key
    /// fails, and [`ProviderError::Store`] when the database fails.
    pub async fn bind(
        &self,
        id: Uuid,
        model: &str,
        web_search_mode: WebSearchMode,
        turn_params: &TurnParams,
    ) -> Result<ProviderBinding<C::Adapter>, ProviderError> {
        let row = self.find_verified_row(id).await?;
        let unlisted;
        let target = match row.models.iter().find(|entry| entry.id == model) {
            Some(entry) => entry,
            None => {
                unlisted = ProviderModel::simple(model, row.api_format, true);
                &unlisted
            }
        };
        let plan = target.resolve_turn(row.api_format, web_search_mode, turn_params);
        let endpoint = self.endpoint_from_row(&row)?;
        Ok(ProviderBinding {
            adapter: self.connector.connect(endpoint),
            api_format: row.api_format,
            plan,
        })
    }

    pub(super) async fn find_verified_row(&self, id: Uuid) -> Result<ProviderRow, ProviderError> {
        let row = self.find_row(id).await?;
        if row.source == ProviderSource::Predefined && preset::find(&row.identifier).is_none() {
            return Err(ProviderError::NotFound);
        }
        Ok(row)
    }

    pub(super) fn endpoint_from_row(&self, row: &ProviderRow) -> Result<Endpoint, ProviderError> {
        Ok(Endpoint {
            api_format: row.api_format,
            api_key: self.open_key(&row.api_key)?,
            base_url: row.base_url.clone(),
            api_path: row.api_path.clone(),
            models_path: row.models_path.clone(),
        })
    }

    /// Fetches the live model list using a stored provider's endpoint and key.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such provider exists,
    /// [`ProviderError::KeyUnreadable`] when opening the key fails,
    /// [`ProviderError::Fetch`] when the endpoint request fails, and
    /// [`ProviderError::Store`] when the database fails.
    pub async fn fetch_models(&self, id: Uuid) -> Result<Vec<String>, ProviderError> {
        let row = self.find_verified_row(id).await?;
        let endpoint = self.endpoint_from_row(&row)?;
        self.connector
            .list_models(endpoint)
            .await
            .map_err(|e| ProviderError::Fetch(e.message))
    }
}
