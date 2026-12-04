//! The agent: assembles one turn from a user's request (provider adapter, session, workspace tools) and runs it on
//! the agent loop, which calls the model through a `crate::model::Adapter`, runs the tools it requests, and stores
//! every message in the session's tree. Hosts map its [`TurnEvent`]s onto their own event types.

mod agent;
mod agent_error;
mod agent_loop;
mod loop_error;
mod running_turns;
mod step;
mod turn_event;

pub use agent::{Agent, TurnRequest};
pub use agent_error::AgentError;
pub use agent_loop::{AgentLoop, TurnInput};
pub use loop_error::LoopError;
pub(crate) use running_turns::RunningTurns;
pub use turn_event::TurnEvent;
