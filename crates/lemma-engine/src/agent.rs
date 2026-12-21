//! Session-scoped run lifecycle (`send_input`, `watch_session_frames`, `abort_session`),
//! in-memory `LoadedTree` cache with LRU byte-budget eviction, `steer` and `follow_up`
//! turn queues, and the multi-step agent loop.

mod agent_error;
mod agent_loop;
mod branch_target;
mod context_limit;
mod history;
mod loaded_tree;
mod loop_error;
mod persist;
mod send_input;
mod service;
mod session_event;
mod session_handle;
mod session_log;
mod session_ops;
mod session_runs;
mod session_slot;
mod session_tree;
mod session_watch;
mod slot_state;
mod status_hub;
mod stream;
mod tool_retention;
mod tool_runtime;
mod tool_step;
mod tree_guard;
mod turn_closure;
mod web_tools;

pub use agent_error::AgentError;
pub use branch_target::BranchTarget;
pub use lemma_core::{TurnParams, WebSearchMode};
pub use send_input::{
    InputDelivery, InputDisposition, QueueDelivery, QueuedInput, SendInputRequest, SendInputResult,
};
pub use service::Agent;
pub use session_event::{
    SessionEvent, SessionEventKind, SessionStatusSnapshot, TurnOutcome, WatchFrame,
};
pub use session_tree::SessionTree;
