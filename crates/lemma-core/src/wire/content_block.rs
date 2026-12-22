use serde::{Deserialize, Serialize};

/// One block of visible message content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ContentBlock {
    /// Generated or user-provided text.
    Text(String),
    /// Model reasoning.
    Thinking(ThinkingBlock),
    /// A request to run a tool.
    ToolCall(ToolCallBlock),
    /// A web search the provider ran.
    WebSearch(WebSearchBlock),
}

/// Model reasoning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ThinkingBlock {
    /// Reasoning text, never empty.
    pub thinking: String,
    /// When the first reasoning arrived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<i64>,
    /// When the reasoning ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<i64>,
}

/// A request to run a tool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ToolCallBlock {
    /// Id of the tool call.
    pub id: String,
    /// Name of the tool.
    pub name: String,
    /// JSON text of the arguments object.
    pub arguments: String,
}

/// A web search the provider ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct WebSearchBlock {
    /// Id of the search.
    pub id: String,
    /// Query or fetched URL; empty when the provider reports none.
    pub query: String,
    /// Sources the provider consulted or cited.
    pub sources: Vec<WebSearchSource>,
}

/// One source of a [`WebSearchBlock`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct WebSearchSource {
    /// Page title, or the URL when none is reported.
    pub title: String,
    /// Page URL.
    pub url: String,
    /// Short excerpt; empty when none is reported.
    pub snippet: String,
}
