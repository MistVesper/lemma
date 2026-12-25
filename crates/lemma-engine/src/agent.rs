//! Session runs (`send_input`, `watch_session_frames`, `abort_session`): one state machine
//! per session decides what each input saves, publishes, and does next (`transition`,
//! `work`), `SessionHandle` carries that out under the session lock, and `SessionRun`
//! performs model requests and tools outside it.

mod agent_error;
mod branch_target;
mod command_environment;
mod context_limit;
mod context_source;
mod detached;
mod event_buffer;
mod history;
mod loaded_tree;
mod open_sessions;
mod persist;
mod run;
mod send_input;
mod service;
mod session_event;
mod session_handle;
mod session_ops;
mod session_run;
mod session_table;
mod session_title;
mod session_tree;
mod session_watch;
mod stream;
mod tool_retention;
mod tool_runtime;
mod transition;
mod turn;
mod web_tools;
mod work;
mod workspace_ops;

pub use agent_error::AgentError;
pub use branch_target::BranchTarget;
pub use send_input::{
    InputDelivery, InputDisposition, QueueDelivery, QueuedInput, SendInputRequest, SendInputResult,
};
pub use service::Agent;
pub use session_event::{EndedRun, SessionEvent, SessionEventKind, TurnOutcome, WatchFrame};
pub use session_table::{ConnectionId, SessionListChange, SessionRow};
pub use session_tree::SessionTree;
