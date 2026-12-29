use std::collections::BTreeMap;

use lemma_core::ApiFormat;
use serde::{Deserialize, Serialize};

use crate::provider_model::ProviderModel;

/// One model provider as kept in `providers.json`: a custom one, or a built-in one whose settings
/// were changed. Its API keys are kept in `auth.db`.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct StoredProvider {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) endpoints: BTreeMap<ApiFormat, StoredEndpoint>,
}

/// The settings and models of a provider in one API format.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct StoredEndpoint {
    pub(crate) enabled: bool,
    pub(crate) base_url: String,
    pub(crate) api_path: String,
    pub(crate) models: Vec<ProviderModel>,
}
