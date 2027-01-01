//! Outgoing HTTP: the transport and its timeouts, server-sent event framing, and the redaction of
//! credentials in diagnostics.

mod byte_stream;
mod failure;
#[cfg(feature = "test-util")]
mod fake_transport;
mod http_transport;
mod json_body;
mod redactor;
mod reqwest_transport;
mod sse_frames;
mod transport_error;

pub use byte_stream::{ByteStream, collect_bytes};
#[cfg(feature = "test-util")]
pub use fake_transport::{BoxResponse, FakeTransport};
pub use http_transport::{HttpTransport, Revalidated};
pub use json_body::serialize_body;
pub use redactor::Redactor;
pub use sse_frames::SseFrames;
pub use transport_error::TransportError;
