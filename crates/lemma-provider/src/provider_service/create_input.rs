use lemma_core::ApiFormat;

use crate::provider_model::ProviderModel;

/// Input for creating a custom provider. `api_key` is plaintext.
#[derive(Debug)]
pub struct CreateProviderInput {
    /// API format of the first endpoint.
    pub api_format: ApiFormat,
    /// Provider id matching `[a-z0-9._-]+`, immutable after creation.
    pub id: String,
    /// Display name; blank stores the id.
    pub name: String,
    /// API base URL starting with `http://` or `https://`.
    pub base_url: String,
    /// Plaintext API key.
    pub api_key: String,
    /// Generation endpoint path override.
    pub api_path: String,
    /// Models and their features.
    pub models: Vec<ProviderModel>,
}
