use serde::{Deserialize, Serialize};

use crate::api_format::ApiFormat;
use crate::model_param::{ModelCapabilities, ParamSpec};

/// A predefined or custom model provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct Provider {
    /// Provider id.
    pub id: String,
    /// Origin of the provider.
    pub source: ProviderSource,
    /// API formats the provider can switch between, its default first; a custom provider has
    /// only the one it was created with.
    pub formats: Vec<ApiFormat>,
    /// Machine identifier, unique within `source` and immutable after creation.
    pub identifier: String,
    /// Display name.
    pub name: String,
    /// Whether the provider's models are selectable.
    pub enabled: bool,
    /// Active API format, one of `formats`. The endpoint and model fields below belong to it.
    pub api_format: ApiFormat,
    /// API base URL.
    pub base_url: String,
    /// Generation path override; empty selects the format default.
    pub api_path: String,
    /// Model-list path override; empty selects the format default.
    pub models_path: String,
    /// Plaintext API key shared by every format; empty when unset.
    pub api_key: String,
    /// Configured models.
    pub models: Vec<Model>,
    /// Whether a predefined provider differs from its built-in preset.
    pub preset_modified: bool,
}

/// Origin of a [`Provider`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ProviderSource {
    /// Built into Lemma and resettable to its preset.
    Predefined,
    /// Created by the user and deletable.
    Custom,
}

/// One model configured on a [`Provider`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct Model {
    /// Model id sent to the upstream API.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Whether the model appears in model pickers.
    pub enabled: bool,
    /// Maximum tokens the model accepts, at least 1; absent when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<i64>,
    /// Vendor brand for icon rendering; empty when undeclared.
    pub vendor: String,
    /// Release date (`YYYY-MM-DD`); empty when undeclared.
    pub release_date: String,
    /// Capabilities mounted on the model.
    pub capabilities: ModelCapabilities,
    /// Request parameters mounted on the model, in catalog order.
    pub params: Vec<ParamSpec>,
}
