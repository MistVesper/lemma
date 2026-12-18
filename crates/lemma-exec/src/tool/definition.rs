use std::fmt::Debug;
use std::pin::Pin;

use lemma_core::ToolSpec;
use serde_json::Value;

use crate::tool::tool_error::ToolError;

/// Dual-channel output returned by a successful tool execution.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    /// Model-facing context text.
    pub content: String,
    /// UI-only structured metadata; omitted when `None`.
    pub details: Option<Value>,
}

/// Callback invoked with incremental output text while a tool executes.
pub type ToolProgress<'exec> = &'exec (dyn Fn(&str) + Send + Sync);

/// Future returned by tool execution.
pub type BoxToolFuture<'exec> =
    Pin<Box<dyn Future<Output = Result<ToolOutput, ToolError>> + Send + 'exec>>;

/// Abstract tool capability runnable by an agent inside an `E`
/// environment.
pub trait Tool<E>: Debug + Send + Sync {
    /// Returns wire specification of the tool.
    fn spec(&self) -> ToolSpec;

    /// Executes the tool inside `env`, reporting incremental output chunks to
    /// `on_update`. The future fails with [`ToolError::Validation`] for
    /// arguments that do not match the tool's parameters and with the
    /// environment's error otherwise.
    fn execute<'exec>(
        &'exec self,
        args: Value,
        env: &'exec E,
        on_update: ToolProgress<'exec>,
    ) -> BoxToolFuture<'exec>;
}
