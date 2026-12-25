use lemma_core::ApiFormat;

use crate::provider_model::ProviderModel;

/// Input for updating a stored provider. A `None` field keeps its current
/// value; `Some` replaces it, and an empty `api_key` clears the key.
///
/// The endpoint and model fields belong to one API format each: they change
/// the format that is active after `api_format` is applied.
#[derive(Debug, Default)]
pub struct UpdateProviderInput {
    /// API format to switch to, restoring the settings it was left with; one of the
    /// provider's formats.
    pub api_format: Option<ApiFormat>,
    /// Display name; blank falls back to the preset name or custom identifier.
    pub name: Option<String>,
    /// API base URL starting with `http://` or `https://`.
    pub base_url: Option<String>,
    /// Plaintext replacement API key; empty clears the key.
    pub api_key: Option<String>,
    /// Generation endpoint path override.
    pub api_path: Option<String>,
    /// Model-list endpoint path override.
    pub models_path: Option<String>,
    /// Enabled flag.
    pub enabled: Option<bool>,
    /// Models and their features.
    pub models: Option<Vec<ProviderModel>>,
}
