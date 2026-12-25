//! Model generation protocols: the only crate that knows the wire formats of model vendors.
//!
//! [`LlmClient`] binds an [`Endpoint`] to the [`ModelAdapter`] of its API format, which translates
//! [`ModelRequest`] values into vendor payloads and vendor streams back into [`StreamEvent`]s, and
//! lists the models of an endpoint.
//!
//! # Adapter invariants
//!
//! - **Base URLs and paths:** the API version segment belongs to `base_url`
//!   for OpenAI Chat Completions and OpenAI Responses (default `/v1`) and to
//!   the default path for Anthropic Messages (`/v1/messages`) and Google
//!   Generative AI (`/v1beta/models/...`). A Google Generative AI path
//!   override may include `{model}`, which is substituted with the model id;
//!   Google Generative AI model list ids strip the `models/` prefix.
//! - **SSE framing and order:** [`SseFrames`](lemma_http::SseFrames) splits a stream into events.
//!   Block start and end events pass through only when the provider reports them, and nothing
//!   after `Done` is read. Every stream ends with exactly one `Done` or one
//!   `Err`: a stream that closes without the format's terminal event ends
//!   with an interrupted reply after its partial events, and a stream that
//!   carried no event of the format at all ends with an endpoint mismatch.
//! - **Failure classification:** every transport, non-2xx, mid-stream, or
//!   parse failure surfaces as a [`ModelError`] carrying the [`Failure`](lemma_core::Failure)
//!   its protocol fields and status select, with the diagnostic masked and
//!   truncated to 8 KiB.
//! - **No retries:** adapters never retry failed requests.
//! - **Reasoning replay:** signed or encrypted reasoning goes back only to
//!   the API format that issued it. A model that mounts
//!   `always_replay_reasoning` also receives unsigned reasoning, and an empty
//!   value where a message has none.
//! - **History timestamps:** outgoing payloads omit persisted thinking and tool-call
//!   `started_at`/`finished_at` timestamps.

mod anthropic_messages;
mod connection;
mod endpoint;
mod error;
mod error_fields;
mod event_stream;
mod google_generative_ai;
mod llm_client;
mod model_adapter;
mod model_error;
mod model_request;
mod models;
mod openai_chat_completions;
mod openai_responses;
mod param_derive;
mod param_resolve;
mod param_value;
mod request;
#[cfg(feature = "test-util")]
mod scripted_endpoints;
#[cfg(feature = "test-util")]
mod scripted_model;
mod sse;
mod stream_event;
mod upstream_request;
mod web_search_tracker;

pub use endpoint::Endpoint;
pub use event_stream::BoxEventStream;
pub use llm_client::LlmClient;
pub use model_adapter::ModelAdapter;
pub use model_error::ModelError;
pub use model_request::ModelRequest;
pub use param_resolve::{
    BuiltinWebSearchWire, CacheControlWire, PromptCacheWire, ResolvedTurnPlan, ResolvedWireParams,
    resolve_turn_params,
};
pub use stream_event::StreamEvent;
