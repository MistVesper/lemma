use std::fmt::Debug;

use bytes::Bytes;
use futures::future::BoxFuture;
use serde_json::Value;

use crate::byte_stream::ByteStream;
use crate::http_transport::Revalidated;
use crate::transport_error::TransportError;

/// The answer of a [`FakeTransport`].
pub type BoxResponse<'fake, R> = BoxFuture<'fake, Result<R, TransportError>>;

/// Answers the requests of an [`HttpTransport`](crate::HttpTransport) in tests, with the contract
/// of its methods of the same names.
pub trait FakeTransport: Debug + Send + Sync + 'static {
    /// Answers a POST with a JSON body.
    fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Bytes,
    ) -> BoxResponse<'_, ByteStream>;

    /// Answers a GET of a JSON document.
    fn get_json(&self, url: String, headers: Vec<(String, String)>) -> BoxResponse<'_, Value>;

    /// Answers a GET of at most `max_bytes`.
    fn get_bytes(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
    ) -> BoxResponse<'_, Bytes>;

    /// Answers a conditional GET of at most `max_bytes`.
    fn get_revalidated(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
        etag: Option<String>,
    ) -> BoxResponse<'_, Revalidated>;
}
