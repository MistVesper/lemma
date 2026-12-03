//! The agent loop: runs one turn over the message tree, calling the model
//! through a `crate::model::Adapter` and executing requested tools. It knows
//! no vendor, credential, or host.
//!
//! The agent: assembles one turn from a user's request (provider adapter,
//! sessions, workspace tools) and runs it on the agent loop.
//! Hosts call only this crate and map its [`TurnEvent`]s onto their own
//! event types.

mod agent_loop;
mod history;
mod loop_error;
mod persist;
mod stream;
mod tool_runtime;
mod turn_event;

pub use agent_loop::{AgentLoop, TurnInput};
pub use loop_error::LoopError;
pub use tool_runtime::ToolRuntime;
pub use turn_event::TurnEvent;

mod active_turns;
mod agent;
mod agent_error;
mod running_turns;
mod web_tools;

pub use crate::session::BranchTarget;
pub use active_turns::ActiveTurns;
pub use agent::{Agent, TurnRequest};
pub use agent_error::AgentError;
