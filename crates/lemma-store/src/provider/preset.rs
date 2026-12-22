use lemma_core::{ApiFormat, ModelCapabilities, ParamDomain, ParamSpec};

use crate::provider::provider_model::ProviderModel;
use crate::provider::stored_provider::StoredProvider;

pub(crate) struct PredefinedProvider {
    pub(crate) identifier: &'static str,
    pub(crate) vendor: &'static str,
    pub(crate) name: &'static str,
    pub(crate) api_format: ApiFormat,
    pub(crate) base_url: &'static str,
    pub(crate) models: fn() -> Vec<ProviderModel>,
}

include!(concat!(env!("OUT_DIR"), "/presets_baked.rs"));

pub(crate) fn catalog() -> &'static [PredefinedProvider] {
    CATALOG
}

pub(crate) fn find(identifier: &str) -> Option<&'static PredefinedProvider> {
    CATALOG.iter().find(|p| p.identifier == identifier)
}

pub(crate) fn catalog_index(identifier: &str) -> Option<usize> {
    CATALOG.iter().position(|p| p.identifier == identifier)
}

impl PredefinedProvider {
    pub(crate) fn default_models(&self) -> Vec<ProviderModel> {
        (self.models)()
    }

    pub(crate) fn is_modified(&self, provider: &StoredProvider) -> bool {
        provider.name != self.name
            || provider.base_url != self.base_url
            || !provider.api_path.is_empty()
            || !provider.models_path.is_empty()
            || provider.models != self.default_models()
    }
}
