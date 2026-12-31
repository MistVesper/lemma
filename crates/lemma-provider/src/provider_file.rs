use lemma_core::{ApiFormat, ModelChoice};
use serde::{Deserialize, Serialize};

use crate::preset;
use crate::provider_error::ProviderError;
use crate::stored_provider::{StoredEndpoint, StoredProvider};
use crate::stored_web_provider::StoredWebProvider;
use crate::web_provider_kind::WebProviderKind;

/// The content of `providers.json`: custom providers in creation order, the built-in model and
/// web providers whose settings were changed, and the optional default model for new sessions.
/// Every other built-in provider has its preset settings.
#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct ProviderFile {
    #[serde(default)]
    pub(crate) providers: Vec<StoredProvider>,
    #[serde(default)]
    pub(crate) web_providers: Vec<StoredWebProvider>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) default_model: Option<ModelChoice>,
}

impl ProviderFile {
    pub(crate) fn provider(&self, id: &str) -> Option<&StoredProvider> {
        self.providers.iter().find(|provider| provider.id == id)
    }

    /// The endpoint in use for `api_format` of a built-in or custom provider.
    pub(crate) fn endpoint(
        &self,
        provider_id: &str,
        api_format: ApiFormat,
    ) -> Option<StoredEndpoint> {
        let stored = self.provider(provider_id);
        match preset::find(provider_id) {
            Some(preset) => preset.merged_endpoint(stored, api_format),
            None => stored?.endpoints.get(&api_format).cloned(),
        }
    }

    /// The entry of a provider to change; a built-in one gets its complete entry here.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such provider exists.
    pub(crate) fn provider_mut(&mut self, id: &str) -> Result<&mut StoredProvider, ProviderError> {
        let Some(preset) = preset::find(id) else {
            return self.custom_mut(id);
        };
        let merged = preset.merged(self.provider(id));
        let stored = self.providers.iter().position(|stored| stored.id == id);
        let index = if let Some(index) = stored {
            self.providers[index] = merged;
            index
        } else {
            self.providers.push(merged);
            self.providers.len() - 1
        };
        Ok(&mut self.providers[index])
    }

    /// The entry of a custom provider to change.
    ///
    /// # Errors
    ///
    /// [`ProviderError::NotFound`] when no such custom provider exists.
    pub(crate) fn custom_mut(&mut self, id: &str) -> Result<&mut StoredProvider, ProviderError> {
        self.providers
            .iter_mut()
            .find(|provider| provider.id == id && preset::find(id).is_none())
            .ok_or(ProviderError::NotFound)
    }

    /// The settings in use for every web provider, in the order of [`WebProviderKind`].
    pub(crate) fn web_providers(&self) -> impl Iterator<Item = StoredWebProvider> {
        WebProviderKind::ALL.into_iter().map(|kind| {
            let stored = self.web_providers.iter().find(|web| web.kind == kind);
            stored
                .cloned()
                .unwrap_or_else(|| StoredWebProvider::preset(kind))
        })
    }

    /// The entry of a web provider to change, added with its preset settings when missing.
    pub(crate) fn web_mut(&mut self, kind: WebProviderKind) -> &mut StoredWebProvider {
        let stored = self.web_providers.iter().position(|web| web.kind == kind);
        let index = stored.unwrap_or_else(|| {
            self.web_providers.push(StoredWebProvider::preset(kind));
            self.web_providers.len() - 1
        });
        &mut self.web_providers[index]
    }
}
