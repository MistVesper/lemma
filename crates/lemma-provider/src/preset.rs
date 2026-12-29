use lemma_core::{ApiFormat, ModelCapabilities, ParamDomain, ParamSpec};

use crate::model_registry::same_host;
use crate::provider_model::ProviderModel;
use crate::stored_provider::{StoredEndpoint, StoredProvider};

/// A vendor compiled into Lemma, reachable through one endpoint per API format.
pub(crate) struct PredefinedProvider {
    pub(crate) id: &'static str,
    pub(crate) name: &'static str,
    /// Offered formats in the canonical order of [`ApiFormat`], at least one.
    pub(crate) formats: &'static [PresetFormat],
}

/// The endpoint and models a vendor offers through one API format.
pub(crate) struct PresetFormat {
    pub(crate) api_format: ApiFormat,
    pub(crate) base_url: &'static str,
    pub(crate) models: fn() -> Vec<ProviderModel>,
}

include!(concat!(env!("OUT_DIR"), "/presets_baked.rs"));

pub(crate) fn catalog() -> &'static [PredefinedProvider] {
    CATALOG
}

pub(crate) fn find(id: &str) -> Option<&'static PredefinedProvider> {
    CATALOG.iter().find(|p| p.id == id)
}

/// The format of a vendor that serves `api_format` on the host of `base_url`.
pub(crate) fn find_format(api_format: ApiFormat, base_url: &str) -> Option<&'static PresetFormat> {
    CATALOG
        .iter()
        .filter_map(|preset| preset.format(api_format))
        .find(|format| same_host(format.base_url, base_url))
}

impl PredefinedProvider {
    fn format(&self, api_format: ApiFormat) -> Option<&PresetFormat> {
        self.formats
            .iter()
            .find(|format| format.api_format == api_format)
    }

    /// The settings in use while `providers.json` holds `stored`: exactly the endpoints of the
    /// offered formats, with preset settings for whatever `stored` lacks.
    pub(crate) fn merged(&self, stored: Option<&StoredProvider>) -> StoredProvider {
        StoredProvider {
            id: self.id.to_owned(),
            name: stored.map_or(self.name, |stored| &stored.name).to_owned(),
            endpoints: self
                .formats
                .iter()
                .map(|format| (format.api_format, format.merged(stored)))
                .collect(),
        }
    }

    /// The endpoint of [`Self::merged`] for `api_format`, or `None` when the vendor does not offer
    /// the format.
    pub(crate) fn merged_endpoint(
        &self,
        stored: Option<&StoredProvider>,
        api_format: ApiFormat,
    ) -> Option<StoredEndpoint> {
        Some(self.format(api_format)?.merged(stored))
    }
}

impl PresetFormat {
    fn merged(&self, stored: Option<&StoredProvider>) -> StoredEndpoint {
        stored
            .and_then(|stored| stored.endpoints.get(&self.api_format))
            .cloned()
            .unwrap_or_else(|| StoredEndpoint {
                enabled: false,
                base_url: self.base_url.to_owned(),
                api_path: String::new(),
                models: (self.models)(),
            })
    }
}
