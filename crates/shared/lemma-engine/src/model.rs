//! Canonical, provider-agnostic trace types and the model interface between the agent loop and
//! adapters. Adapters translate vendor wire formats into these types, the agent loop appends them
//! to the trace, and stores persist them verbatim. Nothing here performs I/O.

use std::pin::Pin;

use chrono::{DateTime, Utc};
use futures::Stream;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ContentBlock {
    Text(TextContent),
    Thinking(ThinkingContent),
    ToolCall(ToolCall),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextContent {
    pub text: String,
}

/// `signature` is the opaque vendor signature that replays the block verbatim; `None` for
/// unsigned reasoning.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ThinkingContent {
    pub thinking: String,
    pub signature: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<DateTime<Utc>>,
}

impl ContentBlock {
    pub fn plain_text(&self) -> Option<&str> {
        match self {
            Self::Text(t) => Some(&t.text),
            _ => None,
        }
    }
}

/// Text blocks concatenated without separators.
pub(crate) fn text_of(content: &[ContentBlock]) -> String {
    content.iter().filter_map(ContentBlock::plain_text).collect()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    #[default]
    Stop,
    Length,
    ToolUse,
    Aborted,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum Message {
    User { content: Vec<ContentBlock> },
    Assistant { content: Vec<ContentBlock>, stop_reason: StopReason, usage: Option<Usage> },
    ToolResult { tool_call_id: String, tool_name: String, content: Vec<ContentBlock>, is_error: bool },
}

impl Message {
    pub fn content(&self) -> &[ContentBlock] {
        match self {
            Self::User { content } | Self::Assistant { content, .. } | Self::ToolResult { content, .. } => content,
        }
    }

    /// Text blocks joined by spaces.
    pub fn visible_text(&self) -> String {
        self.content().iter().filter_map(ContentBlock::plain_text).collect::<Vec<_>>().join(" ")
    }

    pub fn tool_calls(&self) -> impl Iterator<Item = &ToolCall> {
        let content: &[ContentBlock] = match self {
            Self::Assistant { content, .. } => content,
            Self::User { .. } | Self::ToolResult { .. } => &[],
        };
        content.iter().filter_map(|b| match b {
            ContentBlock::ToolCall(call) => Some(call),
            _ => None,
        })
    }
}

/// One incremental event of a streaming model call; `ToolCallDelta` carries raw argument JSON
/// fragments so clients can preview arguments before they parse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    TextStart,
    TextDelta { delta: String },
    TextEnd,
    ThinkingStart,
    ThinkingDelta { delta: String },
    ThinkingEnd { signature: Option<String> },
    ToolCallStart { id: String, name: String },
    ToolCallDelta { delta: String },
    ToolCallEnd { call: ToolCall },
    Done { stop_reason: StopReason, usage: Option<Usage> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub input: i64,
    pub output: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub parameters: Value,
}

#[derive(Debug, Clone)]
pub struct ModelRequest {
    pub model: String,
    pub system_prompt: Option<String>,
    pub messages: Vec<Message>,
    pub tools: Vec<ToolSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiFormat {
    OpenAiCompatible,
    Anthropic,
    Gemini,
}

impl ApiFormat {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OpenAiCompatible => "openai",
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "openai" => Some(Self::OpenAiCompatible),
            "anthropic" => Some(Self::Anthropic),
            "gemini" => Some(Self::Gemini),
            _ => None,
        }
    }
}

/// Connection details of one provider. Empty `base_url`, `api_path`, and `models_path` select the
/// format defaults; an empty `api_key` sends no credentials.
#[derive(Debug, Clone)]
pub struct Endpoint {
    pub api_format: ApiFormat,
    pub base_url: String,
    pub api_key: String,
    pub api_path: String,
    pub models_path: String,
}

pub type BoxEventStream = Pin<Box<dyn Stream<Item = Result<StreamEvent, ModelError>> + Send>>;

/// A model bound to one provider endpoint and its credentials.
pub trait Adapter: Send + Sync {
    fn stream(&self, req: ModelRequest) -> impl Future<Output = Result<BoxEventStream, ModelError>> + Send;
}

/// Binds provider endpoints to adapters and lists their models.
pub trait Connector: Send + Sync + 'static {
    type Adapter: Adapter + 'static;

    fn connect(&self, endpoint: Endpoint) -> Self::Adapter;

    fn list_models(&self, endpoint: Endpoint) -> impl Future<Output = Result<Vec<String>, ModelError>> + Send;
}

#[derive(Debug, Error)]
#[error("{message}")]
pub struct ModelError {
    pub message: String,
}

impl ModelError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
}
