use std::pin::Pin;
use std::time::Duration;

use bytes::Bytes;
use futures::{Stream, StreamExt, stream};
use lemma_core::ModelError;
use reqwest::{Client, ClientBuilder, RequestBuilder, Response, header};
use serde::Serialize;
use serde_json::Value;
use tokio::time;

use crate::adapter::error;

/// Raw response body as a zero-copy byte stream.
pub type ByteStream = Pin<Box<dyn Stream<Item = Result<Bytes, ModelError>> + Send>>;

/// A failed HTTP exchange: a failure the transport classified, or a non-2xx answer whose status
/// and body the API format of the caller classifies.
#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    /// The provider was unreachable, timed out, its body failed to read, or its answer was not
    /// JSON; no API format decides these.
    #[error("{0}")]
    Classified(ModelError),
    /// The provider answered with `status` and `body`.
    #[error("upstream {status}: {body}")]
    Status {
        /// HTTP status of the answer.
        status: u16,
        /// Answer body, read up to the error-body cap.
        body: String,
    },
}

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const GET_TIMEOUT: Duration = Duration::from_secs(10);
const MAX_ERROR_BODY_BYTES: usize = 64 * 1024;

/// Pluggable HTTP layer for provider calls; clones share one underlying client.
pub trait HttpTransport: Clone + Send + Sync + 'static {
    /// Sends a POST with a pre-serialized JSON body and returns the response as a byte
    /// stream.
    ///
    /// # Errors
    ///
    /// [`TransportError`] when the request fails or the status is not 2xx; a
    /// [`TransportError::Status`] carries the response body.
    fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Bytes,
    ) -> impl Future<Output = Result<ByteStream, TransportError>> + Send;

    /// Sends a GET and parses the response body as JSON, within a 10-second
    /// limit.
    ///
    /// # Errors
    ///
    /// [`TransportError`] when the request fails or times out, the status is not
    /// 2xx, or the body is not JSON.
    fn get_json(
        &self,
        url: String,
        headers: Vec<(String, String)>,
    ) -> impl Future<Output = Result<Value, TransportError>> + Send;

    /// Sends a GET and streams up to `max_bytes` of the response body, within a
    /// 10-second limit.
    ///
    /// # Errors
    ///
    /// [`TransportError`] when the request fails or times out, the status is not
    /// 2xx, or the response exceeds `max_bytes`.
    fn get_bytes(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
    ) -> impl Future<Output = Result<Bytes, TransportError>> + Send;
}

/// Default transport backed by reqwest with a 15-second connect timeout, a 10-second total
/// timeout on GETs, and, for POST streams, a 15-minute idle timeout on the wait for the
/// response headers and for each body chunk.
#[derive(Debug, Clone)]
pub struct ReqwestTransport {
    client: Client,
    stream_idle_timeout: Duration,
    get_timeout: Duration,
}

impl ReqwestTransport {
    /// Creates the transport with production connect, stream-idle, and GET timeouts.
    ///
    /// # Errors
    ///
    /// [`ModelError`] when the HTTP client cannot be built.
    pub fn new() -> Result<Self, ModelError> {
        Self::with_timeouts(STREAM_IDLE_TIMEOUT, GET_TIMEOUT)
    }

    /// Creates the transport with a custom stream idle timeout and GET timeout.
    ///
    /// # Errors
    ///
    /// [`ModelError`] when the HTTP client cannot be built.
    pub fn with_timeouts(
        stream_idle_timeout: Duration,
        get_timeout: Duration,
    ) -> Result<Self, ModelError> {
        let client = build_client(Client::builder().connect_timeout(CONNECT_TIMEOUT))?;
        Ok(Self {
            client,
            stream_idle_timeout,
            get_timeout,
        })
    }
}

fn build_client(builder: ClientBuilder) -> Result<Client, ModelError> {
    builder
        .build()
        .map_err(|cause| error::internal(format!("build HTTP client: {cause:?}")))
}

async fn send(req: RequestBuilder) -> Result<Response, TransportError> {
    let resp = req.send().await.map_err(send_failure)?;
    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = error_body(resp).await?;
        return Err(TransportError::Status { status, body });
    }
    Ok(resp)
}

/// The request never produced a response: a timeout is the provider's, every other cause is the
/// network between Lemma and the provider.
fn send_failure(cause: reqwest::Error) -> TransportError {
    TransportError::Classified(if cause.is_timeout() {
        error::timeout(cause)
    } else {
        error::unreachable(cause)
    })
}

async fn error_body(resp: Response) -> Result<String, TransportError> {
    let mut stream = resp.bytes_stream();
    let mut body = Vec::new();
    while body.len() < MAX_ERROR_BODY_BYTES {
        let Some(chunk) = stream.next().await else {
            break;
        };
        body.extend_from_slice(&chunk.map_err(|cause| read_failure(&cause))?);
    }
    body.truncate(MAX_ERROR_BODY_BYTES);
    Ok(String::from_utf8_lossy(&body).into_owned())
}

fn read_failure(cause: &reqwest::Error) -> TransportError {
    TransportError::Classified(error::interrupted(format!("read response body: {cause}")))
}

fn with_headers(mut req: RequestBuilder, headers: Vec<(String, String)>) -> RequestBuilder {
    for (name, value) in headers {
        req = req.header(name, value);
    }
    req
}

impl HttpTransport for ReqwestTransport {
    async fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Bytes,
    ) -> Result<ByteStream, TransportError> {
        let req = with_headers(
            self.client
                .post(&url)
                .header(header::CONTENT_TYPE, "application/json")
                .body(body),
            headers,
        );
        let idle = self.stream_idle_timeout;
        let resp = time::timeout(idle, send(req))
            .await
            .map_err(|_| TransportError::Classified(idle_timeout(idle)))??;
        let timed = stream::try_unfold(resp.bytes_stream(), move |mut s| async move {
            match time::timeout(idle, s.next()).await {
                Ok(Some(Ok(chunk))) => Ok(Some((chunk, s))),
                Ok(Some(Err(cause))) => {
                    Err(error::interrupted(format!("read response body: {cause}")))
                }
                Ok(None) => Ok(None),
                Err(_) => Err(idle_timeout(idle)),
            }
        });
        Ok(Box::pin(timed))
    }

    async fn get_json(
        &self,
        url: String,
        headers: Vec<(String, String)>,
    ) -> Result<Value, TransportError> {
        let req = with_headers(self.client.get(&url).timeout(self.get_timeout), headers);
        let body = send(req)
            .await?
            .bytes()
            .await
            .map_err(|cause| read_failure(&cause))?;
        serde_json::from_slice(&body).map_err(|cause| {
            TransportError::Classified(error::endpoint_mismatch(format!("bad json: {cause}")))
        })
    }

    async fn get_bytes(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
    ) -> Result<Bytes, TransportError> {
        let req = with_headers(self.client.get(&url).timeout(self.get_timeout), headers);
        let resp = send(req).await?;
        if let Some(len) = resp.content_length()
            && len > u64::try_from(max_bytes).unwrap_or(u64::MAX)
        {
            return Err(TransportError::Classified(error::upstream_failure(
                format!("response size {len} exceeds {max_bytes}-byte limit"),
            )));
        }
        let mut stream = resp.bytes_stream();
        let mut out = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|cause| read_failure(&cause))?;
            if out.len().saturating_add(chunk.len()) > max_bytes {
                return Err(TransportError::Classified(error::upstream_failure(
                    format!("response exceeds {max_bytes}-byte limit"),
                )));
            }
            out.extend_from_slice(&chunk);
        }
        Ok(Bytes::from(out))
    }
}

fn idle_timeout(idle: Duration) -> ModelError {
    error::timeout(format!(
        "stream idle timeout after {} seconds",
        idle.as_secs()
    ))
}

pub(crate) fn serialize_body<S: Serialize>(payload: &S) -> Result<Bytes, ModelError> {
    let mut buf = Vec::with_capacity(512);
    serde_json::to_writer(&mut buf, payload)
        .map_err(|e| error::internal(format!("serialize request: {e}")))?;
    Ok(Bytes::from(buf))
}

pub(crate) async fn collect_bytes(mut stream: ByteStream) -> Result<Vec<u8>, ModelError> {
    let mut out = Vec::new();
    while let Some(chunk) = stream.next().await {
        out.extend_from_slice(&chunk?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use lemma_core::FailureReason;
    use reqwest::Client;
    use serde::ser::Error as SerError;
    use serde::{Serialize, Serializer};

    use super::{build_client, serialize_body};

    struct ToggleSerialize(bool);

    impl Serialize for ToggleSerialize {
        fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            if self.0 {
                Err(SerError::custom("boom"))
            } else {
                serializer.serialize_bool(true)
            }
        }
    }

    #[test]
    fn serialize_body_reports_serialization_errors() {
        assert!(serialize_body(&ToggleSerialize(false)).is_ok());
        let failed = serialize_body(&ToggleSerialize(true));
        assert!(
            matches!(
                &failed,
                Err(error) if error.failure.reason == FailureReason::Internal
                    && error.failure.detail.contains("serialize request: boom")
            ),
            "a failing serializer fails as internal with its cause: {failed:?}"
        );
    }

    #[test]
    fn build_client_reports_build_failures() {
        let failed = build_client(Client::builder().user_agent("\n"));
        assert!(
            matches!(
                &failed,
                Err(error) if error.failure.reason == FailureReason::Internal
                    && error.failure.detail.starts_with("build HTTP client:")
            ),
            "a client that cannot be built fails as internal with its cause: {failed:?}"
        );
    }
}
