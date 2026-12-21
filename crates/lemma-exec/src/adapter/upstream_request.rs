use bytes::Bytes;
use futures::StreamExt;
use lemma_core::{BoxEventStream, Endpoint, ModelError};
use serde_json::Value;

use crate::adapter::error;
use crate::adapter::http_transport::{ByteStream, HttpTransport};
use crate::adapter::redactor::Redactor;

/// Posts `body` to `url` with `endpoint`'s credentials, turns the response into
/// events with `parse`, and hides the API key and the URL userinfo in every
/// error the request, its response body, or its parsed events produce.
pub(crate) async fn post_stream<T, P, F>(
    transport: &T,
    endpoint: &Endpoint,
    url: String,
    headers: Vec<(String, String)>,
    body: Bytes,
    parse: P,
) -> Result<BoxEventStream, ModelError>
where
    T: HttpTransport,
    P: FnOnce(ByteStream) -> F + Send,
    F: Future<Output = Result<BoxEventStream, ModelError>> + Send,
{
    let redactor = Redactor::new(&url, &endpoint.api_key);
    let stream = transport
        .post_stream(url, headers, body)
        .await
        .map_err(|e| redactor.apply(&error::transport(endpoint.api_format, e)))?;
    let body_redactor = redactor.clone();
    let bytes: ByteStream =
        Box::pin(stream.map(move |item| item.map_err(|e| body_redactor.apply(&e))));
    let events = parse(bytes).await.map_err(|e| redactor.apply(&e))?;
    Ok(Box::pin(
        events.map(move |item| item.map_err(|e| redactor.apply(&e))),
    ))
}

/// Gets `url` as JSON with `endpoint`'s credentials, hiding the API key and the
/// URL userinfo in the error a failed request produces.
pub(crate) async fn get_json<T: HttpTransport>(
    transport: &T,
    endpoint: &Endpoint,
    url: String,
    headers: Vec<(String, String)>,
) -> Result<Value, ModelError> {
    let redactor = Redactor::new(&url, &endpoint.api_key);
    transport
        .get_json(url, headers)
        .await
        .map_err(|e| redactor.apply(&error::transport(endpoint.api_format, e)))
}
