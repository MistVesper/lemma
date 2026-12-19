//! Model adapters: the only crate that knows vendor wire formats.
//!
//! Each adapter implements `lemma_core::Adapter` for one API format,
//! translating [`ModelRequest`](lemma_core::ModelRequest) values into
//! vendor payloads and vendor streams back into `StreamEvent`s.
//! [`HttpConnector`] implements `lemma_core::Connector`, binding endpoints
//! to adapters, listing their models, and reading the models.dev context
//! window registry over an injectable [`HttpTransport`].
//!
//! # Adapter invariants
//!
//! - **Base URLs and paths:** the API version segment belongs to `base_url`
//!   for OpenAI-compatible endpoints (default `/v1`) and to the default path
//!   for Anthropic (`/v1/messages`) and Gemini (`/v1beta/models/...`). A
//!   Gemini path override may include `{model}`, which is substituted with the
//!   model id; Gemini model list ids strip the `models/` prefix.
//! - **SSE framing and order:** lines end at CRLF, LF, or a lone CR, and a
//!   leading UTF-8 BOM is dropped. Only `data:` lines are parsed; they join
//!   until a blank line, a lone complete JSON line also ends its event, and a
//!   pending line plus event over 64 MiB fails the stream. Block start and end
//!   events pass through only when the provider reports them, and nothing
//!   after `Done` is read. If the upstream body closes without a terminal
//!   chunk, the shared SSE layer emits a final `Done` from what was observed.
//! - **No retries:** adapters never retry failed requests; every transport,
//!   non-2xx upstream, or parse failure surfaces as `ModelError`.
//! - **History timestamps and web backends:** outgoing
//!   [`ModelRequest`](lemma_core::ModelRequest) payloads omit persisted
//!   thinking and tool-call `started_at`/`finished_at` timestamps;
//!   [`NativeWebBackend`], [`ExaWebBackend`], and [`DeepSeekWebBackend`]
//!   implement ``crate::tool`` search and fetch backends over [`HttpTransport`].

mod anthropic_messages;
mod connection;
mod error;
mod gemini_generate;
mod http_connector;
mod http_transport;
mod model_adapter;
mod models;
mod models_dev;
mod open_ai_compatible;
mod open_ai_responses;
mod redactor;
mod request;
mod sse;
mod sse_frames;
mod upstream_request;
mod web;
mod web_search_tracker;

pub use http_connector::HttpConnector;
pub use http_transport::{ByteStream, HttpTransport, ReqwestTransport};
pub use model_adapter::ModelAdapter;
pub use web::{DeepSeekWebBackend, ExaWebBackend, NativeWebBackend};
