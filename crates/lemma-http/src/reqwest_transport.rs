use std::time::Duration;

use bytes::Bytes;
use futures::{StreamExt, stream};
use lemma_core::Failure;
use reqwest::header::{self, HeaderMap, HeaderValue};
use reqwest::{Client, ClientBuilder, RequestBuilder, Response, StatusCode};
use serde_json::Value;
use tokio::time;

use crate::byte_stream::ByteStream;
use crate::failure;
use crate::http_transport::Revalidated;
use crate::transport_error::TransportError;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(15 * 60);
const GET_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_ERROR_BODY_BYTES: usize = 64 * 1024;

/// The transport backed by reqwest, with a total timeout on GETs and, for POST streams, an idle
/// timeout on the wait for the response headers and for each body chunk.
#[derive(Debug, Clone)]
pub(crate) struct ReqwestTransport {
    client: Client,
    stream_idle_timeout: Duration,
    get_timeout: Duration,
}

impl ReqwestTransport {
    /// Creates the transport with production connect, stream-idle, and GET timeouts.
    pub(crate) fn new() -> Result<Self, TransportError> {
        Self::with_timeouts(STREAM_IDLE_TIMEOUT, GET_TIMEOUT)
    }

    fn with_timeouts(
        stream_idle_timeout: Duration,
        get_timeout: Duration,
    ) -> Result<Self, TransportError> {
        let client = build_client(Client::builder().connect_timeout(CONNECT_TIMEOUT))?;
        Ok(Self {
            client,
            stream_idle_timeout,
            get_timeout,
        })
    }

    pub(crate) async fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Bytes,
    ) -> Result<ByteStream, TransportError> {
        let uncompressed = HeaderValue::from_static("identity");
        let req = with_headers(
            self.client
                .post(&url)
                .header(header::CONTENT_TYPE, "application/json")
                .body(body),
            headers,
        )
        .headers(HeaderMap::from_iter([(
            header::ACCEPT_ENCODING,
            uncompressed,
        )]));
        let idle = self.stream_idle_timeout;
        let resp = time::timeout(idle, send(req))
            .await
            .map_err(|_| TransportError::Classified(idle_timeout(idle)))??;
        let timed = stream::try_unfold(resp.bytes_stream(), move |mut s| async move {
            match time::timeout(idle, s.next()).await {
                Ok(Some(Ok(chunk))) => Ok(Some((chunk, s))),
                Ok(Some(Err(cause))) => {
                    Err(failure::interrupted(format!("read response body: {cause}")))
                }
                Ok(None) => Ok(None),
                Err(_) => Err(idle_timeout(idle)),
            }
        });
        Ok(Box::pin(timed))
    }

    pub(crate) async fn get_json(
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
            TransportError::Classified(failure::endpoint_mismatch(format!("bad json: {cause}")))
        })
    }

    pub(crate) async fn get_bytes(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
    ) -> Result<Bytes, TransportError> {
        let req = with_headers(self.client.get(&url).timeout(self.get_timeout), headers);
        read_bounded(send(req).await?, max_bytes).await
    }

    pub(crate) async fn get_revalidated(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
        etag: Option<String>,
    ) -> Result<Revalidated, TransportError> {
        let mut req = with_headers(self.client.get(&url).timeout(self.get_timeout), headers);
        if let Some(etag) = etag {
            req = req.header(header::IF_NONE_MATCH, etag);
        }
        let resp = req.send().await.map_err(send_failure)?;
        if resp.status() == StatusCode::NOT_MODIFIED {
            return Ok(Revalidated::NotModified);
        }
        let resp = require_success(resp).await?;
        let etag = resp
            .headers()
            .get(header::ETAG)
            .and_then(|value| value.to_str().ok())
            .map(ToOwned::to_owned);
        let body = read_bounded(resp, max_bytes).await?;
        Ok(Revalidated::Modified { body, etag })
    }
}

fn build_client(builder: ClientBuilder) -> Result<Client, TransportError> {
    builder.build().map_err(|cause| {
        TransportError::Classified(failure::internal(format!("build HTTP client: {cause:?}")))
    })
}

async fn send(req: RequestBuilder) -> Result<Response, TransportError> {
    require_success(req.send().await.map_err(send_failure)?).await
}

async fn require_success(resp: Response) -> Result<Response, TransportError> {
    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = error_body(resp).await?;
        return Err(TransportError::Status { status, body });
    }
    Ok(resp)
}

/// Reads the decoded body of `resp`, which fails once it exceeds `max_bytes`.
async fn read_bounded(resp: Response, max_bytes: usize) -> Result<Bytes, TransportError> {
    if let Some(len) = resp.content_length()
        && len > u64::try_from(max_bytes).unwrap_or(u64::MAX)
    {
        return Err(TransportError::Classified(failure::upstream_failure(
            format!("response size {len} exceeds {max_bytes}-byte limit"),
        )));
    }
    let mut stream = resp.bytes_stream();
    let mut out = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|cause| read_failure(&cause))?;
        if out.len().saturating_add(chunk.len()) > max_bytes {
            return Err(TransportError::Classified(failure::upstream_failure(
                format!("response exceeds {max_bytes}-byte limit"),
            )));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(Bytes::from(out))
}

/// The request never produced a response: a timeout is the provider's, every other cause is the
/// network between Lemma and the provider.
fn send_failure(cause: reqwest::Error) -> TransportError {
    TransportError::Classified(if cause.is_timeout() {
        failure::timeout(cause)
    } else {
        failure::unreachable(cause)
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

/// The response body ended early: a timeout is the provider's, every other cause interrupted the
/// reply.
fn read_failure(cause: &reqwest::Error) -> TransportError {
    let detail = format!("read response body: {cause}");
    TransportError::Classified(if cause.is_timeout() {
        failure::timeout(detail)
    } else {
        failure::interrupted(detail)
    })
}

fn with_headers(mut req: RequestBuilder, headers: Vec<(String, String)>) -> RequestBuilder {
    for (name, value) in headers {
        req = req.header(name, value);
    }
    req
}

fn idle_timeout(idle: Duration) -> Failure {
    failure::timeout(format!(
        "stream idle timeout after {} seconds",
        idle.as_secs()
    ))
}

#[cfg(test)]
mod tests {
    mod timeouts;

    use lemma_core::FailureReason;
    use reqwest::Client;

    use super::{ReqwestTransport, TransportError, build_client};

    #[test]
    fn build_client_reports_build_failures() {
        let failed = build_client(Client::builder().user_agent("\n"));
        assert!(
            matches!(
                &failed,
                Err(TransportError::Classified(failure)) if failure.reason == FailureReason::Internal
                    && failure.detail.starts_with("build HTTP client:")
            ),
            "a client that cannot be built fails as internal with its cause: {failed:?}"
        );
    }
}
