use lemma_core::{TurnParams, WebSearchMode};
use uuid::Uuid;

use crate::agent::branch_target::BranchTarget;

/// How a user input is delivered relative to any active session run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputDelivery {
    /// Starts a new run on an idle session; fails with [`crate::agent::AgentError::SessionBusy`] when busy.
    Start,
    /// Interrupts a running turn after its current tool call or non-tool step finishes, or starts immediately when idle.
    Steer,
    /// Queues the message to run right after the active turn finishes, or starts immediately when idle.
    FollowUp,
}

/// Queue lane of a pending user input on an active session run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueDelivery {
    /// Steering queue, drained ahead of remaining tool calls or follow-ups.
    Steer,
    /// Follow-up queue, drained after the active turn completes.
    FollowUp,
}

/// Outcome of [`crate::agent::Agent::send_input`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputDisposition {
    /// Started a new session run immediately.
    Started,
    /// Queued in the active run's steer queue.
    QueuedSteer,
    /// Queued in the active run's follow-up queue.
    QueuedFollowUp,
}

/// Snapshot of one pending user message in a session's steer or follow-up queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueuedInput {
    /// Assigned user message ID.
    pub message_id: Uuid,
    /// User message text.
    pub content: String,
    /// Provider ID for this queued turn.
    pub provider_id: Uuid,
    /// Model ID on that provider.
    pub model: String,
    /// Queue lane (`Steer` or `FollowUp`).
    pub delivery: QueueDelivery,
}

/// User input submitted to [`crate::agent::Agent::send_input`].
#[derive(Debug)]
pub struct SendInputRequest {
    /// Session the input belongs to.
    pub session_id: Uuid,
    /// Provider the turn is dispatched to.
    pub provider_id: Uuid,
    /// Model ID on that provider.
    pub model: String,
    /// User message text.
    pub content: String,
    /// Delivery mode relative to an active session run.
    pub delivery: InputDelivery,
    /// Branch point when starting on an idle session.
    pub branch: BranchTarget,
    /// Per-turn web search selection.
    pub web_search_mode: WebSearchMode,
    /// Algebraic per-turn model parameter overrides or model defaults.
    pub params: TurnParams,
}

/// Accepted message ID and disposition returned by [`crate::agent::Agent::send_input`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SendInputResult {
    /// Assigned user message ID.
    pub message_id: Uuid,
    /// Whether the input started immediately or entered a queue.
    pub disposition: InputDisposition,
}
