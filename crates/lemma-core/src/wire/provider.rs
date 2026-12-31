use serde::{Deserialize, Serialize};

use crate::api_format::ApiFormat;
use crate::capability_key::CapabilityKey;
use crate::model_param::ParamSpec;

/// A built-in or custom model provider.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct Provider {
    /// Provider id, immutable and unique among every provider.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Whether the provider is built into Lemma; any other one was created by the user and is
    /// deletable.
    pub builtin: bool,
    /// Whether a reset would remove changes or API keys of a built-in provider; always `false`
    /// for a custom one.
    pub resettable: bool,
    /// Endpoints in the canonical order of [`ApiFormat`], at least one and at most one per format.
    pub endpoints: Vec<ProviderEndpoint>,
}

/// The connection of a [`Provider`] in one API format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ProviderEndpoint {
    /// Endpoint id, `<provider id>:<API format>`.
    pub id: String,
    /// API format.
    pub api_format: ApiFormat,
    /// Whether the endpoint's models are selectable.
    pub enabled: bool,
    /// API base URL.
    pub base_url: String,
    /// Generation path override; empty selects the format default.
    pub api_path: String,
    /// Plaintext API key; empty when unset.
    pub api_key: String,
    /// Configured models.
    pub models: Vec<Model>,
}

/// One model configured on a [`ProviderEndpoint`].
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
    /// Capabilities mounted on the model, in catalog order without duplicates.
    pub capabilities: Vec<CapabilityKey>,
    /// Request parameters mounted on the model, in catalog order.
    pub params: Vec<ParamSpec>,
}
