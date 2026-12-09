use chrono::{DateTime, Utc};
use lemma_core::WebSearchSource;
use serde_json::Value;
use uuid::Uuid;

use crate::send_input::QueuedInput;

/// One sequenced event emitted during a session run.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionEvent {
    /// Monotonic 1-based sequence number within the session.
    pub seq: u64,
    /// Server instant at which the event occurred.
    pub occurred_at: DateTime<Utc>,
    /// Payload variant of the event.
    pub kind: SessionEventKind,
}

/// Payload variants of [`SessionEvent`].
#[derive(Debug, Clone, PartialEq)]
pub enum SessionEventKind {
    /// A settled user message started a new turn.
    TurnStarted {
        /// User message ID.
        message_id: Uuid,
        /// Parent message ID under which the user message was appended; `None` at the root.
        parent_id: Option<Uuid>,
        /// User message text.
        content: String,
        /// Provider ID bound for this turn.
        provider_id: Uuid,
        /// Model ID bound for this turn.
        model: String,
    },
    /// A new assistant model step started streaming.
    StepStarted {
        /// Assistant message ID.
        message_id: Uuid,
        /// Parent message ID of this assistant step in the session tree.
        parent_id: Uuid,
        /// Provider ID bound for this step.
        provider_id: Uuid,
        /// Model ID bound for this step.
        model: String,
    },
    /// Incremental visible text delta on the 0-based `block_index` content block.
    TextDelta {
        /// 0-based index of the block in the assistant message.
        block_index: u32,
        /// Incremental text chunk.
        content: String,
    },
    /// Incremental reasoning delta on the 0-based `block_index` content block.
    ThinkingDelta {
        /// 0-based index of the block in the assistant message.
        block_index: u32,
        /// Incremental reasoning chunk.
        content: String,
    },
    /// A tool call at `block_index` began execution.
    ToolCallStarted {
        /// 0-based index of the tool call block in the assistant message.
        block_index: u32,
        /// Provider-assigned call ID.
        call_id: String,
        /// Tool wire name.
        name: String,
        /// Serialized JSON invocation arguments.
        arguments: String,
    },
    /// Incremental live output emitted while a tool is running.
    ToolCallUpdated {
        /// Provider-assigned call ID.
        call_id: String,
        /// Incremental output chunk.
        output_delta: String,
    },
    /// A tool call finished and its settled result was persisted.
    ToolCallFinished {
        /// Provider-assigned call ID.
        call_id: String,
        /// Model-facing tool result text.
        content: String,
        /// True when the tool reported a failure or was skipped.
        is_error: bool,
        /// UI-only structured metadata, when produced by the tool.
        details: Option<Value>,
    },
    /// A server-executed web search started at `block_index`.
    WebSearchStarted {
        /// 0-based index of the web search block in the assistant message.
        block_index: u32,
        /// Provider-assigned search identifier.
        id: String,
        /// Search query or fetched URL, when already known at start.
        query: String,
    },
    /// A server-executed web search completed.
    WebSearchFinished {
        /// Provider-assigned search identifier.
        id: String,
        /// Search query or fetched URL.
        query: String,
        /// Consulted or cited web sources.
        sources: Vec<WebSearchSource>,
    },
    /// The session's pending steer and follow-up queue changed.
    QueueUpdated {
        /// Remaining queued inputs (`Steer` in FIFO order followed by `FollowUp` in FIFO order).
        items: Vec<QueuedInput>,
    },
    /// The active user turn completed cleanly.
    TurnDone,
    /// The active session run was cancelled.
    TurnAborted,
    /// The active session run failed.
    TurnError {
        /// Error description.
        message: String,
    },
}
