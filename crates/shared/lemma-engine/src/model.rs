//! Canonical, provider-agnostic agent trace types.
//!
//! These types are the single language spoken by every layer of the system:
//! provider adapters translate vendor wire formats into them, the agent loop
//! appends them to the trace, and stores persist them verbatim. Nothing here
//! performs I/O.
//!
//! Model interface between the agent loop and model adapters: the request
//! one step sends, the stream it receives, and the contracts that bind a
//! provider endpoint to an adapter. It performs no IO.

mod content_block;
mod message;
mod stream_event;
mod tool_spec;
mod usage;

pub use content_block::{ContentBlock, TextContent, ThinkingContent, ToolCall};
pub use message::{Message, StopReason};
pub use stream_event::StreamEvent;
pub use tool_spec::ToolSpec;
pub use usage::Usage;

mod adapter;
mod endpoint;
mod model_error;
mod model_request;

pub use adapter::{Adapter, BoxEventStream, Connector};
pub use endpoint::{ApiFormat, Endpoint};
pub use model_error::ModelError;
pub use model_request::ModelRequest;
