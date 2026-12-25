use lemma_core::ApiFormat;
use uuid::Uuid;

use crate::provider_model::ProviderModel;
use crate::stored_provider::ProviderSource;

/// Unified view of a predefined or custom provider.
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderView {
    /// Provider id.
    pub id: Uuid,
    /// Origin (`Predefined` or `Custom`).
    pub source: ProviderSource,
    /// Machine identifier unique within `source`, immutable after creation.
    pub identifier: String,
    /// Display name.
    pub name: String,
    /// API formats the provider can switch between, the preset's default first; a custom
    /// provider has only the one it was created with.
    pub formats: Vec<ApiFormat>,
    /// Active API format, whose endpoint and models the fields below hold.
    pub api_format: ApiFormat,
    /// API base URL.
    pub base_url: String,
    /// Generation endpoint path override.
    pub api_path: String,
    /// Model-list endpoint path override.
    pub models_path: String,
    /// Plaintext API key; empty when unset.
    pub api_key: String,
    /// Configured models and their Layer-1 features.
    pub models: Vec<ProviderModel>,
    /// Enabled flag.
    pub enabled: bool,
    /// True when a predefined provider's stored configuration differs from preset defaults.
    pub preset_modified: bool,
}
