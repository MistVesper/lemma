//! Tool specifications, execution environment abstractions, and turn
//! cancellation.
//!
//! # Execution invariants
//!
//! - [`LocalExecEnv`] confines file reads and writes, and the directory a command
//!   starts in, to its root directories: paths containing `..` are rejected, and
//!   every path canonicalizes its nearest existing ancestor before appending
//!   missing components so symlinks escaping the roots and dangling symlinks are
//!   both rejected. With several roots, every path must be absolute. The engine
//!   data directory is out of reach below a root that contains it; only a root
//!   inside it gives access to that root.
//! - [`ShellTool`] runs commands in `workdir`, by default the only root, in the
//!   [`HostShell`] of [`ExecEnvironment`], with a 1–3600 s timeout (default 300 s) and
//!   retains the first and last 16 KB of each output stream. After the command
//!   exits, output from processes it left running is read for up to 200 ms, then its whole
//!   process tree is terminated. On timeout or cancellation the tree gets
//!   `SIGTERM` and up to 2 s to exit before `SIGKILL` to the process group on
//!   Unix (engine shutdown skips the grace). On Windows the command starts
//!   suspended, joins a kill-on-close Job Object before it runs, and
//!   terminating the tree terminates that Job.
//! - Commands inherit the environment of the engine process with the changes of
//!   [`ExecEnvironment`], which the file tools do not use.
//! - [`WebSearchTool`] and [`WebFetchTool`] try configured backends in rank
//!   order and fall back on any error; [`WebSearchTool`] advertises its first
//!   backend's [`ToolSpec`](lemma_core::ToolSpec) and forwards only normalized `query` and
//!   `num_results` arguments (`fallback_args`) to fallback backends.

mod builtin;
mod cancel_token;
mod definition;
mod exec_env;
mod exec_environment;
mod host_directory_error;
mod host_directory_list;
mod host_shell;
mod local_exec_env;
mod output_capture;
#[cfg(windows)]
mod powershell_script;
mod process_tree;
mod shell_detection;
mod tool_error;
mod tool_registry;
mod web;

pub use builtin::{ReadFileTool, ShellTool, WriteFileTool};
pub use cancel_token::CancelToken;
pub use definition::{BoxToolFuture, Tool, ToolOutput, ToolProgress};
pub use exec_env::{CommandStop, ExecCommandResult, ExecEnv};
pub use exec_environment::ExecEnvironment;
pub use host_directory_error::HostDirectoryError;
pub use host_directory_list::{HostDirectoryEntry, HostDirectoryList, list_host_directories};
pub use host_shell::HostShell;
pub use local_exec_env::LocalExecEnv;
pub use tool_error::ToolError;
pub use tool_registry::ToolRegistry;
pub use web::{BoxWebFuture, WebFetchBackend, WebFetchTool, WebSearchBackend, WebSearchTool};
