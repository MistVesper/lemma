use std::sync::Arc;

use chrono::{DateTime, Utc};
use lemma_core::{Failure, WebSearchSource};
use lemma_store::session::Message as StoredMessage;
use uuid::Uuid;

use crate::agent::send_input::QueuedInput;

/// Terminal outcome recorded when a session run finishes.
#[derive(Debug, Clone, PartialEq)]
pub enum TurnOutcome {
    /// Active run completed cleanly.
    Done,
    /// Active run was cancelled.
    Aborted,
    /// Active run failed.
    Error {
        /// Failure that ended the run.
        failure: Failure,
    },
}

/// Global sidebar status snapshot for one session.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionStatusSnapshot {
    /// Session UUID.
    pub session_id: Uuid,
    /// User message UUID currently running, or `None` when idle.
    pub active_message_id: Option<Uuid>,
    /// Terminal outcome of the most recent run, when known.
    pub last_outcome: Option<TurnOutcome>,
    /// Server instant of this status update.
    pub updated_at: DateTime<Utc>,
}

/// One batched frame emitted by [`crate::agent::Agent::watch_session_frames`].
#[derive(Debug, Clone, PartialEq)]
pub struct WatchFrame {
    /// Coalesced events in monotonic `seq` order.
    pub events: Vec<SessionEvent>,
    /// Current non-zero epoch of the session's events; it changes when the session has left
    /// memory.
    pub epoch: u64,
    /// True when the caller's `(epoch, after_seq)` cursor is stale, resumes inside omitted tool
    /// output, trails by more than 4 MiB of tool output, or finds an idle session with nothing to
    /// replay; the caller reloads the full tree.
    pub reset: bool,
    /// Outcome of the latest run; `None` while one is active or when none has ended.
    pub last_outcome: Option<TurnOutcome>,
}

/// One sequenced event emitted during a session run.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionEvent {
    /// Monotonic 1-based sequence number within the session's current epoch.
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
    /// A user, assistant, or tool-result message node settled in the session tree.
    MessageSettled {
        /// Complete settled message record.
        message: Arc<StoredMessage>,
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
        /// Failure that ended the run.
        failure: Failure,
    },
}
