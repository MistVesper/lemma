use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

use crate::content_block::ContentBlock;
use crate::usage::Usage;

/// Why a generation ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    /// The model finished its response.
    Stop,
    /// Output hit the maximum token limit.
    Length,
    /// The model is calling tools and expects results.
    ToolUse,
    /// The request was cancelled.
    Aborted,
    /// The provider's content policy ended the response early.
    ContentFilter,
}

/// One message in the canonical trace.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "role", rename_all = "snake_case")]
pub enum Message {
    /// A user-authored message.
    User {
        /// Message content blocks.
        content: Vec<ContentBlock>,
        /// Rendered context that changed with this message, which the model reads as
        /// instructions where it can and otherwise ahead of `content`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        context_update: Option<String>,
    },
    /// An assistant turn produced by a model.
    Assistant {
        /// Message content blocks.
        content: Vec<ContentBlock>,
        /// Why this turn ended.
        stop_reason: StopReason,
        /// Token usage for this turn, when reported.
        usage: Option<Usage>,
    },
    /// The result of executing a tool call.
    ToolResult {
        /// Id of the originating tool call.
        tool_call_id: String,
        /// Name of the executed tool.
        tool_name: String,
        /// Result content blocks.
        content: Vec<ContentBlock>,
        /// True when the tool reported a failure.
        is_error: bool,
        /// UI-only structured metadata omitted from model prompts.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        details: Option<serde_json::Value>,
        /// Server instant at which tool execution started.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        started_at: Option<DateTime<Utc>>,
        /// Server instant at which the tool result arrived.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        finished_at: Option<DateTime<Utc>>,
    },
}

impl Message {
    /// Content blocks of any message variant.
    #[must_use]
    pub fn content(&self) -> &[ContentBlock] {
        match self {
            Self::User { content, .. }
            | Self::Assistant { content, .. }
            | Self::ToolResult { content, .. } => content,
        }
    }
}
