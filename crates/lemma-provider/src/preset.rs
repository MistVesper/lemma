use std::iter;

use lemma_core::{ApiFormat, ModelCapabilities, ParamDomain, ParamSpec};

use crate::model_registry::same_host;
use crate::provider_model::ProviderModel;
use crate::stored_provider::{StoredFormat, StoredProvider};

/// A vendor compiled into Lemma, reachable through one or more API formats with one API key.
pub(crate) struct PredefinedProvider {
    pub(crate) identifier: &'static str,
    pub(crate) name: &'static str,
    pub(crate) default_format: PresetFormat,
    pub(crate) other_formats: &'static [PresetFormat],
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

pub(crate) fn find(identifier: &str) -> Option<&'static PredefinedProvider> {
    CATALOG.iter().find(|p| p.identifier == identifier)
}

pub(crate) fn catalog_index(identifier: &str) -> Option<usize> {
    CATALOG.iter().position(|p| p.identifier == identifier)
}

/// The format of a vendor that serves `api_format` on the host of `base_url`.
pub(crate) fn find_format(api_format: ApiFormat, base_url: &str) -> Option<&'static PresetFormat> {
    CATALOG
        .iter()
        .filter_map(|preset| preset.format(api_format))
        .find(|format| same_host(format.base_url, base_url))
}

impl PredefinedProvider {
    /// Every supported format in preset order, the default one first.
    pub(crate) fn formats(&self) -> impl Iterator<Item = &PresetFormat> {
        iter::once(&self.default_format).chain(self.other_formats)
    }

    pub(crate) fn format(&self, api_format: ApiFormat) -> Option<&PresetFormat> {
        self.formats()
            .find(|format| format.api_format == api_format)
    }

    pub(crate) fn is_modified(&self, provider: &StoredProvider) -> bool {
        let is_default = |stored: &StoredFormat| {
            self.format(stored.api_format)
                .is_some_and(|format| format.to_stored() == *stored)
        };
        provider.name != self.name
            || provider.active.api_format != self.default_format.api_format
            || !is_default(&provider.active)
            || !provider.inactive.iter().all(is_default)
    }
}

impl PresetFormat {
    pub(crate) fn to_stored(&self) -> StoredFormat {
        StoredFormat {
            api_format: self.api_format,
            base_url: self.base_url.to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: (self.models)(),
        }
    }
}
