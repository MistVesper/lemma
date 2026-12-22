use uuid::Uuid;

use lemma_core::Connector;

use crate::provider::preset;
use crate::provider::provider_error::ProviderError;
use crate::provider::stored_provider::{ProviderSource, StoredProvider};

use super::provider_view::ProviderView;
use super::providers::ProviderService;
use super::web;

impl<C: Connector> ProviderService<C> {
    /// Appends missing predefined model providers and built-in web providers in
    /// one write; writes nothing when none is missing.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Store`] when `providers.json` cannot be written.
    pub async fn seed_defaults(&self) -> Result<(), ProviderError> {
        let complete = self
            .settings
            .read(|settings| {
                missing_predefined(&settings.providers).next().is_none()
                    && web::missing_web(&settings.web_providers).next().is_none()
            })
            .await;
        if complete {
            return Ok(());
        }
        self.settings
            .update(|settings| {
                let predefined: Vec<_> = missing_predefined(&settings.providers).collect();
                settings.providers.extend(predefined);
                let web: Vec<_> = web::missing_web(&settings.web_providers).collect();
                settings.web_providers.extend(web);
                Ok(())
            })
            .await
    }

    /// Restores a predefined provider's name, endpoints, and models to built-in
    /// defaults while preserving its stored API key and enabled state.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such predefined provider exists,
    /// [`ProviderError::KeyUnreadable`] when opening the stored key fails, and
    /// [`ProviderError::Store`] when `providers.json` cannot be written.
    pub async fn reset(&self, id: Uuid) -> Result<ProviderView, ProviderError> {
        let reset = self
            .settings
            .update(|settings| {
                let current = settings.provider_mut(id)?;
                if current.source != ProviderSource::Predefined {
                    return Err(ProviderError::NotFound);
                }
                let preset = preset::find(&current.identifier).ok_or(ProviderError::NotFound)?;
                preset.name.clone_into(&mut current.name);
                preset.base_url.clone_into(&mut current.base_url);
                current.api_path.clear();
                current.models_path.clear();
                current.models = preset.default_models();
                Ok(current.clone())
            })
            .await?;
        self.view(&reset)?.ok_or(ProviderError::NotFound)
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
            api_format: preset.api_format,
            source: ProviderSource::Predefined,
            identifier: preset.identifier.to_owned(),
            name: preset.name.to_owned(),
            base_url: preset.base_url.to_owned(),
            api_key: String::new(),
            api_path: String::new(),
            models_path: String::new(),
            models: preset.default_models(),
            enabled: false,
        })
}
