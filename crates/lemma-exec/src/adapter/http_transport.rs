use std::pin::Pin;
use std::time::Duration;

use bytes::Bytes;
use futures::{Stream, StreamExt, stream};
use lemma_core::ModelError;
use reqwest::{Client, RequestBuilder, Response, header};
use serde::Serialize;
use serde_json::Value;
use tokio::time;

use crate::adapter::error;

/// Raw response body as a zero-copy byte stream.
pub type ByteStream = Pin<Box<dyn Stream<Item = Result<Bytes, ModelError>> + Send>>;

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
    /// [`ModelError`] when the request fails or the status is not 2xx; the
    /// error carries the response body.
    fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Bytes,
    ) -> impl Future<Output = Result<ByteStream, ModelError>> + Send;

    /// Sends a GET and parses the response body as JSON, within a 10-second
    /// limit.
    ///
    /// # Errors
    ///
    /// [`ModelError`] when the request fails or times out, the status is not
    /// 2xx, or the body is not JSON.
    fn get_json(
        &self,
        url: String,
        headers: Vec<(String, String)>,
    ) -> impl Future<Output = Result<Value, ModelError>> + Send;

    /// Sends a GET and streams up to `max_bytes` of the response body, within a
    /// 10-second limit.
    ///
    /// # Errors
    ///
    /// [`ModelError`] when the request fails or times out, the status is not
    /// 2xx, or the response exceeds `max_bytes`.
    fn get_bytes(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
    ) -> impl Future<Output = Result<Bytes, ModelError>> + Send;
}

/// Default transport backed by reqwest with a 15-second connect timeout and,
/// for POST streams, a 15-minute idle timeout on the wait for the response
/// headers and for each body chunk.
#[derive(Debug, Clone)]
pub struct ReqwestTransport {
    client: Client,
    stream_idle_timeout: Duration,
}

impl Default for ReqwestTransport {
    fn default() -> Self {
        Self::with_stream_idle_timeout(STREAM_IDLE_TIMEOUT)
    }
}

impl ReqwestTransport {
    /// Creates the transport with production connect and stream-idle timeouts.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates the transport with a custom stream idle timeout.
    #[must_use]
    pub fn with_stream_idle_timeout(stream_idle_timeout: Duration) -> Self {
        let client = Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .build()
            .unwrap_or_default();
        Self {
            client,
            stream_idle_timeout,
        }
    }
}

async fn send(req: RequestBuilder) -> Result<Response, ModelError> {
    let resp = req.send().await.map_err(error::transport)?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = error_body(resp).await?;
        return Err(error::http(status.as_u16(), &text));
    }
    Ok(resp)
}

async fn error_body(resp: Response) -> Result<String, ModelError> {
    let mut stream = resp.bytes_stream();
    let mut body = Vec::new();
    while body.len() < MAX_ERROR_BODY_BYTES {
        let Some(chunk) = stream.next().await else {
            break;
        };
        body.extend_from_slice(&chunk.map_err(error::transport)?);
    }
    body.truncate(MAX_ERROR_BODY_BYTES);
    Ok(String::from_utf8_lossy(&body).into_owned())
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
    ) -> Result<ByteStream, ModelError> {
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
            .map_err(|_| idle_timeout(idle))??;
        let timed = stream::try_unfold(resp.bytes_stream(), move |mut s| async move {
            match time::timeout(idle, s.next()).await {
                Ok(Some(Ok(chunk))) => Ok(Some((chunk, s))),
                Ok(Some(Err(err))) => Err(error::transport(err)),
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
    ) -> Result<Value, ModelError> {
        let req = with_headers(self.client.get(&url).timeout(GET_TIMEOUT), headers);
        send(req).await?.json().await.map_err(error::transport)
    }

    async fn get_bytes(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
    ) -> Result<Bytes, ModelError> {
        let req = with_headers(self.client.get(&url).timeout(GET_TIMEOUT), headers);
        let resp = send(req).await?;
        if let Some(len) = resp.content_length()
            && len > u64::try_from(max_bytes).unwrap_or(u64::MAX)
        {
            return Err(ModelError::new(format!(
                "response size {len} exceeds {max_bytes}-byte limit"
            )));
        }
        let mut stream = resp.bytes_stream();
        let mut out = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(error::transport)?;
            if out.len().saturating_add(chunk.len()) > max_bytes {
                return Err(ModelError::new(format!(
                    "response exceeds {max_bytes}-byte limit"
                )));
            }
            out.extend_from_slice(&chunk);
        }
        Ok(Bytes::from(out))
    }
}

fn idle_timeout(idle: Duration) -> ModelError {
    error::transport(format!(
        "stream idle timeout after {} seconds",
        idle.as_secs()
    ))
}

pub(crate) fn serialize_body<S: Serialize>(payload: &S) -> Result<Bytes, ModelError> {
    let mut buf = Vec::with_capacity(512);
    serde_json::to_writer(&mut buf, payload)
        .map_err(|e| error::protocol(format!("serialize request: {e}")))?;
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
    use serde::ser::Error as SerError;
    use serde::{Serialize, Serializer};

    use super::serialize_body;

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
        let res = serialize_body(&ToggleSerialize(true));
        assert!(
            res.err()
                .is_some_and(|e| e.message.contains("serialize request: boom")),
            "expected serialize error"
        );
    }
}
