use serde::{Deserialize, Serialize};

/// A web search and fetch provider.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct WebProvider {
    /// Provider id: `native`, `exa`, or `deepseek`.
    pub id: String,
    /// Backend of the provider.
    pub kind: WebProviderKind,
    /// Display name.
    pub name: String,
    /// Whether calls may use the provider.
    pub enabled: bool,
    /// Plaintext API key; empty when unset or for [`WebProviderKind::Native`].
    pub api_key: String,
    /// Position in the search fallback order, lowest first; [`WebProviderKind::Native`] has no
    /// search and keeps 0.
    pub search_rank: i32,
    /// Position in the fetch fallback order, lowest first.
    pub fetch_rank: i32,
}

/// Backend of a [`WebProvider`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum WebProviderKind {
    /// Local HTTP fetch without an account.
    Native,
    /// Exa search and fetch.
    Exa,
    /// DeepSeek search and fetch.
    DeepSeek,
}

/// Operation with its own fallback order of web providers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum WebFunction {
    /// Web search.
    Search,
    /// URL fetch.
    Fetch,
}

/// Changes to a web provider; an absent field keeps its value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct UpdateWebProviderRequest {
    /// Web provider to change.
    pub id: String,
    /// Plaintext API key; empty clears it and disables the provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    /// Whether calls may use the provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
}

/// A new fallback order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SetWebProviderOrderRequest {
    /// Operation to order.
    pub function: WebFunction,
    /// Every web provider supporting the operation, in the order calls try them.
    pub ids: Vec<String>,
}
