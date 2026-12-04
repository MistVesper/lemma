//! Model adapters: the only module that knows vendor wire formats.
//!
//! - The API version segment belongs to `base_url` for OpenAI-compatible endpoints (default `/v1`)
//!   and to the default path for Anthropic (`/v1/messages`) and Gemini (`/v1beta/models/...`). A
//!   Gemini path override may include `{model}`; Gemini model list ids strip the `models/` prefix.
//! - Adapters never retry; every transport, non-2xx upstream, or parse failure surfaces as
//!   `ModelError`.

mod anthropic;
mod gemini;
mod http_connector;
mod http_transport;
mod openai;
mod sse;
mod web;

pub use http_connector::{HttpConnector, ModelAdapter};
pub use http_transport::{ByteStream, HttpTransport, ReqwestTransport};
pub use web::{DeepSeekWebBackend, ExaWebBackend, NativeWebBackend};
