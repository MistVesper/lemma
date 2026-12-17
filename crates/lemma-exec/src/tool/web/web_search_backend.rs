use std::fmt::Debug;
use std::pin::Pin;

use lemma_core::ToolSpec;
use serde_json::Value;

use crate::tool::cancel_token::CancelToken;
use crate::tool::tool_error::ToolError;

/// Future returned by a web search or fetch backend.
pub type BoxWebFuture<'exec> =
    Pin<Box<dyn Future<Output = Result<Value, ToolError>> + Send + 'exec>>;

/// One provider capable of executing a web search.
pub trait WebSearchBackend: Debug + Send + Sync {
    /// Returns the provider name included in normalized results.
    fn name(&self) -> &'static str;

    /// Returns the provider-specific `web_search` tool specification.
    fn spec(&self) -> ToolSpec;

    /// Executes a search and returns normalized result JSON, aborting when `cancel` fires.
    fn search<'exec>(&'exec self, args: Value, cancel: &'exec CancelToken) -> BoxWebFuture<'exec>;

    /// Translates only the query and result count from the primary arguments.
    fn fallback_args(&self, args: &Value) -> Value;
}
