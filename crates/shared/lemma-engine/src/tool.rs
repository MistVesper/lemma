//! The tools a turn offers the model.
//!
//! - File tools stay inside the session directory: a path with `..` is rejected, and the nearest
//!   existing ancestor of a path is canonicalized, so links that leave the directory and dangling
//!   links are rejected as well.
//! - `bash` runs in the directory (`cmd /C` on Windows, `sh -c` elsewhere) for 1 to 3600 s (default
//!   300 s) and keeps the first and last 16 KB of each stream. On timeout or cancellation the whole
//!   process tree stops: `SIGTERM`, then `SIGKILL` 2 s later, to the process group on Unix, and
//!   `taskkill /T /F` on Windows.

mod builtin;
mod local_exec_env;
mod output_capture;
mod tool;
mod web;

pub use local_exec_env::{CommandStop, ExecCommandResult, LocalExecEnv};
pub use tokio_util::sync::CancellationToken as CancelToken;
pub use tool::{BoxToolFuture, Tool, ToolError};
pub use web::{WebFetchBackend, WebFetchTool, WebSearchBackend, WebSearchTool};
