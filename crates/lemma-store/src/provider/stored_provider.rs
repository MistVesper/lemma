use serde::{Deserialize, Serialize};
use uuid::Uuid;

use lemma_core::ApiFormat;

use crate::provider::provider_model::ProviderModel;

/// Origin of a stored provider record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProviderSource {
    /// Seeded from Lemma's built-in catalog and resettable to preset defaults.
    Predefined,
    /// Created by the user and removable.
    Custom,
}

/// One model provider as kept in `providers.json`; `api_key` is plaintext and shared by
/// every format.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct StoredProvider {
    pub(crate) id: Uuid,
    pub(crate) source: ProviderSource,
    pub(crate) identifier: String,
    pub(crate) name: String,
    pub(crate) api_key: String,
    pub(crate) enabled: bool,
    /// The format every request uses.
    pub(crate) active: StoredFormat,
    /// Formats the user switched away from, kept with their settings; a supported format
    /// absent here still has its preset settings.
    pub(crate) inactive: Vec<StoredFormat>,
}

/// The endpoint and models of a provider in one API format.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct StoredFormat {
    pub(crate) api_format: ApiFormat,
    pub(crate) base_url: String,
    pub(crate) api_path: String,
    pub(crate) models_path: String,
    pub(crate) models: Vec<ProviderModel>,
}
