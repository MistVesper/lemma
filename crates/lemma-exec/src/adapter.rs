//! Model adapters: the only crate that knows vendor wire formats.
//!
//! Each adapter implements `lemma_core::Adapter` for one API format,
//! translating [`ModelRequest`](lemma_core::ModelRequest) values into
//! vendor payloads and vendor streams back into `StreamEvent`s.
//! [`HttpConnector`] implements `lemma_core::Connector`, binding endpoints
//! to adapters, listing their models, and reading the models.dev model
//! registry over an injectable [`HttpTransport`].
//!
//! # Adapter invariants
//!
//! - **Base URLs and paths:** the API version segment belongs to `base_url`
//!   for OpenAI Chat Completions and OpenAI Responses (default `/v1`) and to
//!   the default path for Anthropic Messages (`/v1/messages`) and Google
//!   Generative AI (`/v1beta/models/...`). A Google Generative AI path
//!   override may include `{model}`, which is substituted with the model id;
//!   Google Generative AI model list ids strip the `models/` prefix.
//! - **SSE framing and order:** lines end at CRLF, LF, or a lone CR, and a
//!   leading UTF-8 BOM is dropped. Only `data:` lines are parsed; they join
//!   until a blank line, a lone complete JSON line also ends its event, and a
//!   pending line plus event over 64 MiB fails the stream. Block start and end
//!   events pass through only when the provider reports them, and nothing
//!   after `Done` is read. Every stream ends with exactly one `Done` or one
//!   `Err`: a stream that closes without the format's terminal event ends
//!   with an interrupted reply after its partial events, and a stream that
//!   carried no event of the format at all ends with an endpoint mismatch.
//! - **Failure classification:** every transport, non-2xx, mid-stream, or
//!   parse failure surfaces as a `ModelError` carrying the `lemma_core::Failure`
//!   its protocol fields and status select, with the diagnostic masked and
//!   truncated to 8 KiB.
//! - **No retries:** adapters never retry failed requests.
//! - **Reasoning replay:** signed or encrypted reasoning goes back only to
//!   the API format that issued it. A model that mounts
//!   `always_replay_reasoning` also receives unsigned reasoning, and an empty
//!   value where a message has none.
//! - **History timestamps and web backends:** outgoing
//!   [`ModelRequest`](lemma_core::ModelRequest) payloads omit persisted
//!   thinking and tool-call `started_at`/`finished_at` timestamps;
//!   [`NativeWebBackend`], [`ExaWebBackend`], and [`DeepSeekWebBackend`]
//!   implement ``crate::tool`` search and fetch backends over [`HttpTransport`].

mod anthropic_messages;
mod connection;
mod error;
mod error_fields;
mod google_generative_ai;
mod http_connector;
mod http_transport;
mod model_adapter;
mod models;
mod models_dev;
mod openai_chat_completions;
mod openai_responses;
mod redactor;
mod request;
mod sse;
mod sse_frames;
mod upstream_request;
mod web;
mod web_search_tracker;

pub use http_connector::HttpConnector;
pub use http_transport::{ByteStream, HttpTransport, ReqwestTransport, TransportError};
pub use model_adapter::ModelAdapter;
pub use web::{DeepSeekWebBackend, ExaWebBackend, NativeWebBackend};
