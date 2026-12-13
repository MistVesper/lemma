use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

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
    /// Call arguments, already parsed from the wire form.
    pub arguments: serde_json::Value,
    /// Format-scoped token required to replay this call in multi-step turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replay: Option<ToolCallReplay>,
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
