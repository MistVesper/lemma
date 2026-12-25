//! The tools agents call: the [`Tool`] interface and registry, the built-in file and shell tools,
//! and the web search and fetch tools with their backends.
//!
//! # Invariants
//!
//! - [`ReadFileTool`], [`WriteFileTool`], and [`ShellTool`] work through an
//!   [`ExecEnv`](lemma_workspace::ExecEnv), which confines them. [`ShellTool`] runs commands in
//!   `workdir`, by default the only root, with a 1–3600 s timeout (default 300 s).
//! - [`WebSearchTool`] and [`WebFetchTool`] try configured backends in rank
//!   order and fall back on any error; [`WebSearchTool`] advertises its first
//!   backend's [`ToolSpec`](lemma_core::ToolSpec) and forwards only normalized `query` and
//!   `num_results` arguments (`fallback_args`) to fallback backends.
//! - [`NativeWebBackend`], [`ExaWebBackend`], and [`DeepSeekWebBackend`] send every request over
//!   the [`HttpTransport`](lemma_http::HttpTransport) they are given.

mod builtin;
mod tool;
mod tool_error;
mod tool_registry;
mod web;

pub use builtin::{ReadFileTool, ShellTool, WriteFileTool};
pub use tool::{BoxToolFuture, Tool, ToolOutput, ToolProgress};
pub use tool_error::ToolError;
pub use tool_registry::ToolRegistry;
pub use web::{
    BoxWebFuture, DeepSeekWebBackend, ExaWebBackend, NativeWebBackend, WebFetchBackend,
    WebFetchTool, WebSearchBackend, WebSearchTool,
};
