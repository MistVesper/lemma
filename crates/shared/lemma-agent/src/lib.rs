//! Session-scoped run lifecycle (`send_input`, `watch_session`, `abort_session`),
//! `steer` and `follow_up` turn queues, and the multi-step agent loop.
//!
//! Hosts call [`Agent`] and map its [`SessionEvent`] stream onto transport events.
//!
//! # Run invariants
//!
//! - **Step loop and settled-only persistence:** [`Agent::send_input`] validates
//!   inputs and either starts a new run when the session is idle (under any
//!   [`InputDelivery`]) or queues [`InputDelivery::Steer`] /
//!   [`InputDelivery::FollowUp`] inputs onto the active run. At turn start the
//!   loop appends the settled user message, advances `leaf_id`, and emits
//!   [`SessionEventKind::TurnStarted`]. Each step folds the root-to-leaf
//!   context path, emits [`SessionEventKind::StepStarted`], streams 0-based
//!   block deltas, and appends the settled assistant message before executing
//!   tools or finishing the turn.
//! - **Dual-channel tools and steering:** tool calls execute in block order
//!   ([`SessionEventKind::ToolCallStarted`], live
//!   [`SessionEventKind::ToolCallUpdated`] chunks, and
//!   [`SessionEventKind::ToolCallFinished`]) and persist model-facing `content`
//!   separately from UI-only `details`. If a `Steer` input is waiting when a
//!   tool finishes, remaining sibling tool calls are persisted as skipped error
//!   results (`"Skipped due to user steering."`) so vendor tool pairing stays
//!   valid, and the steered user turn begins immediately. Queued `FollowUp`
//!   turns chain after [`SessionEventKind::TurnDone`] within the same run.
//! - **Session watching and EOF:** [`Agent::watch_session`] replays buffered
//!   events of the active or latest run with `seq > after_seq`, follows live
//!   events while the run is active, and terminates cleanly as soon as the run
//!   is idle so non-streaming HTTP chunk readers never park indefinitely.

mod agent;
mod agent_error;
mod agent_loop;
mod history;
mod loop_error;
mod persist;
mod send_input;
mod session_event;
mod session_runs;
mod session_slot;
mod stream;
mod tool_runtime;
mod web_tools;

pub use agent::Agent;
pub use agent_error::AgentError;
pub use lemma_model::{RequestOptions, WebSearchMode};
pub use lemma_session::BranchTarget;
pub use send_input::{
    InputDelivery, InputDisposition, QueueDelivery, QueuedInput, SendInputRequest, SendInputResult,
};
pub use session_event::{SessionEvent, SessionEventKind};
