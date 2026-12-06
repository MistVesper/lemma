//! Turn lifecycle (`start`, `resume`, `abort`) and the multi-step agent loop.
//!
//! Hosts call [`Agent`] and map its [`TurnEvent`] stream onto transport events.
//!
//! # Turn invariants
//!
//! - **Step loop and settlement order:** [`Agent::start`] validates inputs,
//!   claims the session's single active turn slot, resolves the branch parent
//!   and inherited API format, binds the provider adapter, opens tools, and
//!   spawns the turn. Before the first step, the loop appends the settled user
//!   message, advances `leaf_id`, emits [`TurnEvent::UserAppended`], and
//!   updates `last_model`. Each step folds the root-to-leaf context path
//!   (omitting unanswered tool calls, and omitting all tool calls, tool
//!   results, and thinking blocks when `tool_calling` is disabled while stored
//!   messages keep them), appends a `streaming` assistant placeholder
//!   ([`TurnEvent::AssistantStarted`]), streams the model, and settles the
//!   placeholder (`done`, `aborted`, or `error` with usage and thinking/tool
//!   `started_at`/`finished_at` timestamps) before emitting terminal events or
//!   executing tools.
//! - **Tool execution:** only `StopReason::ToolUse` with at least one tool call
//!   on a tool-capable model executes tools ([`TurnEvent::ToolStarted`] /
//!   [`TurnEvent::ToolFinished`]), records call timestamps on the assistant
//!   message, appends each settled tool result message while advancing
//!   `leaf_id`, and starts the next step. Unknown tools and tool execution
//!   errors become `is_error` tool results for the next step rather than
//!   failing the turn. File and shell tools run in a `LocalExecEnv` rooted at
//!   the session's bound directory or `<workspaces_dir>/<session_id>`; web
//!   tools resolve enabled search/fetch backend order at turn start so settings
//!   changes apply on the next turn.
//! - **Detached execution, resume, and abort:** turns run to completion in the
//!   background even if a caller drops the live stream, retaining an unbounded
//!   event log and [`lemma_tool::CancelToken`] keyed by the user message ID.
//!   [`Agent::resume`] replays logged events from `offset` (preserving server
//!   timestamps) and follows live events until the turn finishes; [`Agent::abort`]
//!   cancels the token, settling any streaming placeholder as `aborted`,
//!   terminating a running `bash` process tree while other running tools
//!   finish, and ending the turn before the next step.

mod active_turns;
mod agent;
mod agent_error;
mod agent_loop;
mod history;
mod loop_error;
mod persist;
mod running_turns;
mod stream;
mod tool_runtime;
mod turn_event;
mod web_tools;

pub use active_turns::ActiveTurns;
pub use agent::{Agent, TurnRequest};
pub use agent_error::AgentError;
pub use lemma_session::BranchTarget;
pub use turn_event::TurnEvent;
