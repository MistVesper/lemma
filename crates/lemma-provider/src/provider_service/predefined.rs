use uuid::Uuid;

use crate::auth_store;
use crate::preset;
use crate::provider_error::ProviderError;
use crate::stored_provider::{ProviderSource, StoredProvider};

use super::provider_view::ProviderView;
use super::providers::{self, ProviderService};
use super::web;

impl ProviderService {
    /// Appends missing predefined model providers and built-in web providers in
    /// one write; writes nothing when none is missing.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Store`] when `providers.json` cannot be written.
    pub async fn seed_defaults(&self) -> Result<(), ProviderError> {
        let mut transaction = self.begin().await;
        let file = &mut transaction.file;
        let predefined: Vec<_> = missing_predefined(&file.providers).collect();
        let web: Vec<_> = web::missing_web(&file.web_providers).collect();
        if predefined.is_empty() && web.is_empty() {
            return Ok(());
        }
        file.providers.extend(predefined);
        file.web_providers.extend(web);
        transaction.commit().await
    }

    /// Restores a predefined provider's name, default API format, and the endpoints and
    /// models of all its formats while preserving its stored API key and enabled state.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such predefined provider exists and
    /// [`ProviderError::Store`] when `providers.json` cannot be written.
    pub async fn reset(&self, id: Uuid) -> Result<ProviderView, ProviderError> {
        let mut transaction = self.begin().await;
        let api_key = transaction
            .credentials
            .secret(&auth_store::provider_credential_id(id));
        let current = transaction.file.provider_mut(id)?;
        if current.source != ProviderSource::Predefined {
            return Err(ProviderError::NotFound);
        }
        let preset = preset::find(&current.identifier).ok_or(ProviderError::NotFound)?;
        preset.name.clone_into(&mut current.name);
        current.active = preset.default_format.to_stored();
        current.inactive.clear();
        let reset = providers::view(current, api_key).ok_or(ProviderError::NotFound)?;
        transaction.commit().await?;
        Ok(reset)
    }
}

fn missing_predefined(stored: &[StoredProvider]) -> impl Iterator<Item = StoredProvider> {
    preset::catalog()
        .iter()
        .filter(|preset| {
            !stored.iter().any(|provider| {
                provider.source == ProviderSource::Predefined
                    && provider.identifier == preset.identifier
            })
        })
        .map(|preset| StoredProvider {
            id: Uuid::new_v4(),
            source: ProviderSource::Predefined,
            identifier: preset.identifier.to_owned(),
            name: preset.name.to_owned(),
            enabled: false,
            active: preset.default_format.to_stored(),
            inactive: Vec::new(),
        })
}
