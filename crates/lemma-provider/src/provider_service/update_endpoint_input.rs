use crate::provider_model::ProviderModel;

/// Input for updating an endpoint. A `None` field keeps its current value; `Some` replaces it,
/// and an empty `api_key` clears the key.
#[derive(Debug, Default)]
pub struct UpdateEndpointInput {
    /// API base URL starting with `http://` or `https://`.
    pub base_url: Option<String>,
    /// Plaintext replacement API key; empty clears the key.
    pub api_key: Option<String>,
    /// Generation endpoint path override.
    pub api_path: Option<String>,
    /// Enabled flag.
    pub enabled: Option<bool>,
    /// Models and their features.
    pub models: Option<Vec<ProviderModel>>,
}
