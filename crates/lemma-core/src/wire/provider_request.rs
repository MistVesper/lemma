use serde::{Deserialize, Serialize};

use crate::api_format::ApiFormat;
use crate::wire::provider::Model;

/// A custom provider to create.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateProviderRequest {
    /// Machine identifier in printable ASCII, unique among custom providers.
    pub identifier: String,
    /// Display name; blank stores the identifier.
    pub name: String,
    /// API format.
    pub api_format: ApiFormat,
    /// API base URL starting with `http://` or `https://`.
    pub base_url: String,
    /// Plaintext API key; empty when unset.
    pub api_key: String,
    /// Generation path override; empty selects the format default.
    pub api_path: String,
    /// Model-list path override; empty selects the format default.
    pub models_path: String,
    /// Models to configure.
    pub models: Vec<Model>,
}

/// Changes to a provider; an absent field keeps its value. The endpoint and model fields change
/// the format that is active after `api_format` is applied.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct UpdateProviderRequest {
    /// Provider to change.
    pub id: String,
    /// API format to switch to, one of the provider's formats; it returns with the endpoint and
    /// models it was left with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_format: Option<ApiFormat>,
    /// Display name; blank restores the preset name or the identifier.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// API base URL starting with `http://` or `https://`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    /// Plaintext API key; empty clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    /// Whether the provider's models are selectable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// Generation path override; empty selects the format default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_path: Option<String>,
    /// Model-list path override; empty selects the format default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models_path: Option<String>,
    /// Complete model list replacing the stored one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<Model>>,
}

/// A predefined provider to restore.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ResetProviderRequest {
    /// Provider to restore.
    pub id: String,
}

/// A custom provider to delete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct DeleteProviderRequest {
    /// Provider to delete.
    pub id: String,
}

/// A provider whose model ids to fetch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FetchModelsRequest {
    /// Provider to ask.
    pub id: String,
}

/// Model ids to build default models for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct NewModelsRequest {
    /// API format of the provider the models are for.
    pub api_format: ApiFormat,
    /// Base URL of that provider, selecting the models.dev provider whose context windows apply.
    pub base_url: String,
    /// Model ids.
    pub ids: Vec<String>,
}

/// A provider and model to test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CheckProviderRequest {
    /// Provider to test.
    pub id: String,
    /// Model id the request is sent to.
    pub model: String,
}
