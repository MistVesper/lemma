use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::thinking_replay::ThinkingReplay;
use crate::tool_call_replay::ToolCallReplay;

/// One block of message content, independent of any vendor format.
///
/// Thinking blocks sit at the same level as text: every reasoning model
/// (DeepSeek, Claude extended thinking, OpenAI o-series) normalizes into
/// this single representation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    /// Plain generated or user-provided text.
    Text(TextContent),
    /// Model reasoning produced alongside the visible answer.
    Thinking(ThinkingContent),
    /// A request to execute a named tool.
    ToolCall(ToolCall),
    /// A web search executed natively by the upstream provider.
    WebSearch(WebSearchContent),
}

/// Plain text block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextContent {
    /// The text itself.
    pub text: String,
}

/// Model reasoning block.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThinkingContent {
    /// The reasoning text; empty for opaque redacted or encrypted reasoning blocks.
    pub thinking: String,
    /// Format-scoped token required to replay this block in multi-step turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay: Option<ThinkingReplay>,
    /// Server instant of the first reasoning delta.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    /// Server instant of the first non-thinking event after reasoning began.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
}

/// A tool invocation requested by the model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    /// Provider-assigned call id; results reference it.
    pub id: String,
    /// Tool name as advertised to the model.
    pub name: String,
    /// Validated JSON object arguments; empty object when `invalid_arguments` is set.
    pub arguments: Map<String, Value>,
    /// Diagnostic message when the model emitted malformed or non-object JSON arguments.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invalid_arguments: Option<String>,
    /// Format-scoped token required to replay this call in multi-step turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay: Option<ToolCallReplay>,
}

impl ToolCall {
    /// Constructs a tool call with an already-validated JSON object argument map.
    #[must_use]
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        arguments: Map<String, Value>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            arguments,
            invalid_arguments: None,
            replay: None,
        }
    }

    /// Parses raw wire JSON arguments into an object map, recording `invalid_arguments`
    /// instead of storing non-object values when parsing fails.
    #[must_use]
    pub fn from_raw_arguments(
        id: impl Into<String>,
        name: impl Into<String>,
        raw: &str,
        replay: Option<ToolCallReplay>,
    ) -> Self {
        let (arguments, invalid_arguments) = parse_raw_arguments(raw);
        Self {
            id: id.into(),
            name: name.into(),
            arguments,
            invalid_arguments,
            replay,
        }
    }

    /// Normalizes a decoded JSON value into an object map, recording `invalid_arguments`
    /// when `value` is neither an object nor `null`.
    #[must_use]
    pub fn from_value(
        id: impl Into<String>,
        name: impl Into<String>,
        value: Value,
        replay: Option<ToolCallReplay>,
    ) -> Self {
        let (arguments, invalid_arguments) = parse_value_arguments(value);
        Self {
            id: id.into(),
            name: name.into(),
            arguments,
            invalid_arguments,
            replay,
        }
    }
}

fn parse_raw_arguments(raw: &str) -> (Map<String, Value>, Option<String>) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (Map::new(), None);
    }
    match serde_json::from_str::<Value>(trimmed) {
        Ok(Value::Object(map)) => (map, None),
        Ok(_) => (
            Map::new(),
            Some(format!("expected a JSON object, got {trimmed}")),
        ),
        Err(err) => (Map::new(), Some(format!("{err} in {trimmed}"))),
    }
}

fn parse_value_arguments(value: Value) -> (Map<String, Value>, Option<String>) {
    match value {
        Value::Object(map) => (map, None),
        Value::Null => (Map::new(), None),
        other => (
            Map::new(),
            Some(format!("expected a JSON object, got {other}")),
        ),
    }
}

/// One cited web result returned by a provider-executed web search.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebSearchSource {
    /// Human-readable page title, or the URL when no title was reported.
    pub title: String,
    /// Target page URL.
    pub url: String,
    /// Short excerpt or annotation, when reported by the provider.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub snippet: String,
}

/// A web search executed server-side by the model provider within a single step.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WebSearchContent {
    /// Provider-assigned search block or item identifier.
    pub id: String,
    /// Search query or fetched URL, when reported by the provider.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub query: String,
    /// Consulted or cited web sources.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sources: Vec<WebSearchSource>,
}

impl ContentBlock {
    /// The visible text of a text block, returning `None` for structured
    /// content kinds.
    #[must_use]
    pub fn plain_text(&self) -> Option<&str> {
        match self {
            Self::Text(t) => Some(&t.text),
            _ => None,
        }
    }

    /// Whether this block renders in client message views (false for opaque
    /// replay-only reasoning blocks with empty text).
    #[must_use]
    pub fn is_visible(&self) -> bool {
        !matches!(self, Self::Thinking(t) if t.thinking.is_empty())
    }
}
