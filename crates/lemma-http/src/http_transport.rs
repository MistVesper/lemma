#[cfg(feature = "test-util")]
use std::sync::Arc;

use bytes::Bytes;
use serde_json::Value;

use crate::byte_stream::ByteStream;
#[cfg(feature = "test-util")]
use crate::fake_transport::FakeTransport;
use crate::reqwest_transport::ReqwestTransport;
use crate::transport_error::TransportError;

/// The answer to a conditional GET.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Revalidated {
    /// The document still has the entity tag the request named.
    NotModified,
    /// The current document.
    Modified {
        /// The decoded response body.
        body: Bytes,
        /// Entity tag that revalidates `body`, when the server sent one.
        etag: Option<String>,
    },
}

/// HTTP layer of every outgoing request; clones share one underlying client.
///
/// Connecting is limited to 15 seconds and a GET to 20 seconds in total. A POST stream fails after
/// 15 minutes without response headers or without another body chunk. A GET accepts gzip, and
/// [`Self::get_bytes`] and [`Self::get_revalidated`] apply their `max_bytes` to the decoded body; a
/// POST asks for an uncompressed stream, so that no gateway holds events back to compress them.
#[derive(Debug, Clone)]
pub struct HttpTransport(Backend);

#[derive(Debug, Clone)]
enum Backend {
    Reqwest(ReqwestTransport),
    #[cfg(feature = "test-util")]
    Fake(Arc<dyn FakeTransport>),
}

impl HttpTransport {
    /// Creates the transport.
    ///
    /// # Errors
    ///
    /// [`TransportError::Classified`] when the HTTP client cannot be built.
    pub fn new() -> Result<Self, TransportError> {
        ReqwestTransport::new().map(|client| Self(Backend::Reqwest(client)))
    }

    /// Creates a transport whose requests `fake` answers.
    #[cfg(feature = "test-util")]
    #[must_use]
    pub fn fake(fake: impl FakeTransport) -> Self {
        Self(Backend::Fake(Arc::new(fake)))
    }

    /// Sends a POST with a pre-serialized JSON body and returns the response as a byte
    /// stream.
    ///
    /// # Errors
    ///
    /// [`TransportError`] when the request fails or the status is not 2xx; a
    /// [`TransportError::Status`] carries the response body.
    pub async fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Bytes,
    ) -> Result<ByteStream, TransportError> {
        match &self.0 {
            Backend::Reqwest(client) => client.post_stream(url, headers, body).await,
            #[cfg(feature = "test-util")]
            Backend::Fake(fake) => fake.post_stream(url, headers, body).await,
        }
    }

    /// Sends a GET and parses the response body as JSON, within a 20-second
    /// limit.
    ///
    /// # Errors
    ///
    /// [`TransportError`] when the request fails or times out, the status is not
    /// 2xx, or the body is not JSON.
    pub async fn get_json(
        &self,
        url: String,
        headers: Vec<(String, String)>,
    ) -> Result<Value, TransportError> {
        match &self.0 {
            Backend::Reqwest(client) => client.get_json(url, headers).await,
            #[cfg(feature = "test-util")]
            Backend::Fake(fake) => fake.get_json(url, headers).await,
        }
    }

    /// Sends a GET and streams up to `max_bytes` of the response body, within a
    /// 20-second limit.
    ///
    /// # Errors
    ///
    /// [`TransportError`] when the request fails or times out, the status is not
    /// 2xx, or the response exceeds `max_bytes`.
    pub async fn get_bytes(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
    ) -> Result<Bytes, TransportError> {
        match &self.0 {
            Backend::Reqwest(client) => client.get_bytes(url, headers, max_bytes).await,
            #[cfg(feature = "test-util")]
            Backend::Fake(fake) => fake.get_bytes(url, headers, max_bytes).await,
        }
    }

    /// Sends a GET that returns the document only when it no longer has the entity tag `etag`;
    /// without `etag` the GET is unconditional. Limits are those of [`Self::get_bytes`].
    ///
    /// # Errors
    ///
    /// [`TransportError`] when the request fails or times out, the status is
    /// neither 304 nor 2xx, or the response exceeds `max_bytes`.
    pub async fn get_revalidated(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
        etag: Option<String>,
    ) -> Result<Revalidated, TransportError> {
        match &self.0 {
            Backend::Reqwest(client) => client.get_revalidated(url, headers, max_bytes, etag).await,
            #[cfg(feature = "test-util")]
            Backend::Fake(fake) => fake.get_revalidated(url, headers, max_bytes, etag).await,
        }
    }
}
