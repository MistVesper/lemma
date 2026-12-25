//! The local host that sessions work on: bound directories and named workspaces, installed shells,
//! the execution environment stored in `environment.json`, and confined file access and commands.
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
//! - Commands run in the [`HostShell`] of [`ExecEnvironment`] and keep the first and last 16 KB of
//!   each output stream. After the command
//!   exits, output from processes it left running is read for up to 200 ms, then its whole
//!   process tree is terminated. On timeout or cancellation the tree gets
//!   `SIGTERM` and up to 2 s to exit before `SIGKILL` to the process group on
//!   Unix (engine shutdown skips the grace). On Windows the command starts
//!   suspended, joins a kill-on-close Job Object before it runs, and
//!   terminating the tree terminates that Job.
//! - Commands inherit the environment of the engine process with the changes of
//!   [`ExecEnvironment`], which file access does not use.

mod cancel_token;
mod command_environment;
mod environment_error;
mod environment_rules;
mod environment_service;
mod exec_env;
mod exec_environment;
mod exec_error;
mod host_directory_error;
mod host_directory_list;
mod host_shell;
mod local_exec_env;
mod output_capture;
#[cfg(windows)]
mod powershell_script;
mod process_tree;
mod shell_detection;
mod stored_environment;
mod workspace_error;
mod workspace_name;
mod workspace_service;

pub use cancel_token::CancelToken;
pub use command_environment::{HostPlaces, command_environment};
pub use environment_error::EnvironmentError;
pub use environment_service::EnvironmentService;
pub use exec_env::{CommandStop, ExecCommandResult, ExecEnv};
pub use exec_environment::ExecEnvironment;
pub use exec_error::ExecError;
pub use host_directory_error::HostDirectoryError;
pub use host_directory_list::{HostDirectoryEntry, HostDirectoryList, list_host_directories};
pub use host_shell::HostShell;
pub use local_exec_env::LocalExecEnv;
pub use workspace_error::WorkspaceError;
pub use workspace_service::WorkspaceService;
