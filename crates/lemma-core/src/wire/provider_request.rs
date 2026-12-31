use serde::{Deserialize, Serialize};

use crate::api_format::ApiFormat;
use crate::model_choice::ModelChoice;
use crate::wire::provider::Model;

/// A custom provider to create with one enabled endpoint.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CreateProviderRequest {
    /// Provider id of lowercase ASCII letters, digits, `.`, `_`, and `-`, unique among built-in
    /// and custom providers.
    pub id: String,
    /// Display name; blank stores the id.
    pub name: String,
    /// API format of the first endpoint.
    pub api_format: ApiFormat,
    /// API base URL starting with `http://` or `https://`.
    pub base_url: String,
    /// Plaintext API key; empty when unset.
    pub api_key: String,
    /// Generation path override; empty selects the format default.
    pub api_path: String,
    /// Models to configure.
    pub models: Vec<Model>,
}

/// A new display name of a provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct UpdateProviderRequest {
    /// Provider to rename.
    pub id: String,
    /// Display name; blank restores the preset name of a built-in provider, or the id of a custom
    /// one.
    pub name: String,
}

/// Changes to an endpoint; an absent field keeps its value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct UpdateProviderEndpointRequest {
    /// Endpoint to change.
    pub endpoint_id: String,
    /// API base URL starting with `http://` or `https://`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    /// Plaintext API key; empty clears it, which disables the endpoint of a built-in provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    /// Whether the endpoint's models are selectable.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// Generation path override; empty selects the format default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_path: Option<String>,
    /// Complete model list replacing the stored one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<Model>>,
}

/// An endpoint to add to a custom provider, disabled and without models.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AddProviderEndpointRequest {
    /// Custom provider to extend.
    pub provider_id: String,
    /// API format, which the provider has no endpoint for yet.
    pub api_format: ApiFormat,
    /// API base URL starting with `http://` or `https://`.
    pub base_url: String,
}

/// An endpoint to remove from a custom provider that has others.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RemoveProviderEndpointRequest {
    /// Endpoint to remove.
    pub endpoint_id: String,
}

/// A built-in provider to restore.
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

/// An endpoint whose model ids to fetch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct FetchModelsRequest {
    /// Endpoint to ask.
    pub endpoint_id: String,
}

/// Model ids to build default models for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct NewModelsRequest {
    /// API format of the endpoint the models are for.
    pub api_format: ApiFormat,
    /// Base URL of that endpoint, selecting the models.dev provider whose context windows apply.
    pub base_url: String,
    /// Model ids.
    pub ids: Vec<String>,
}

/// An endpoint and model to test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CheckProviderRequest {
    /// Endpoint to test.
    pub endpoint_id: String,
    /// Model id the request is sent to.
    pub model: String,
}

/// Default model to store for new sessions; absent restores automatic selection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SetDefaultModelRequest {
    /// Default model for new sessions; absent restores automatic selection.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<ModelChoice>,
}
