use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::provider::provider_error::ProviderError;
use crate::provider::stored_provider::StoredProvider;
use crate::provider::stored_web_provider::StoredWebProvider;

/// The content of `providers.json`. Custom providers are listed in the order of
/// `providers`, which is their creation order.
#[derive(Clone, Default, Serialize, Deserialize)]
pub(crate) struct ProviderFile {
    pub(crate) providers: Vec<StoredProvider>,
    pub(crate) web_providers: Vec<StoredWebProvider>,
}

impl ProviderFile {
    pub(crate) fn provider_mut(&mut self, id: Uuid) -> Result<&mut StoredProvider, ProviderError> {
        self.providers
            .iter_mut()
            .find(|provider| provider.id == id)
            .ok_or(ProviderError::NotFound)
    }
}
