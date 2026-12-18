use serde::{Deserialize, Serialize};

use crate::StopReason;
use crate::content_block::{ToolCall, WebSearchContent};
use crate::thinking_replay::ThinkingReplay;
use crate::usage::Usage;

/// One incremental event from a streaming provider call.
///
/// Adapters emit this closed set and report block boundaries only when the
/// provider does: a delta may arrive without a preceding start event, and
/// `ThinkingEnd` may carry a replay token without an open thinking block. The
/// agent loop groups the events into content blocks. `ToolCallDelta` carries
/// raw argument JSON fragments so UIs can preview arguments before they parse.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    /// A text block started.
    TextStart,
    /// A fragment of generated text.
    TextDelta {
        /// New text since the previous event.
        delta: String,
    },
    /// The current text block finished.
    TextEnd,
    /// A thinking block started.
    ThinkingStart,
    /// A fragment of reasoning text.
    ThinkingDelta {
        /// New reasoning text since the previous event.
        delta: String,
    },
    /// The current thinking block finished.
    ThinkingEnd {
        /// Format-scoped replay token, when the provider issues one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replay: Option<ThinkingReplay>,
    },
    /// A tool call started.
    ToolCallStart {
        /// Provider-assigned call id.
        id: String,
        /// Tool name.
        name: String,
    },
    /// A fragment of the tool call's argument JSON.
    ToolCallDelta {
        /// Raw JSON fragment.
        delta: String,
    },
    /// A tool call completed with fully parsed arguments.
    ToolCallEnd {
        /// The completed call.
        call: ToolCall,
    },
    /// A server-executed web search started.
    WebSearchStart {
        /// Provider-assigned search identifier.
        id: String,
        /// Search query or URL, when reported at start.
        query: String,
    },
    /// A server-executed web search completed.
    WebSearchEnd {
        /// The settled search record and its cited sources.
        search: WebSearchContent,
    },
    /// Generation finished successfully.
    Done {
        /// Why generation stopped.
        stop_reason: StopReason,
        /// Token usage, when the provider reports it.
        usage: Option<Usage>,
    },
}
