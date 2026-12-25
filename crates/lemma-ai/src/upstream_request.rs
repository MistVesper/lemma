use bytes::Bytes;
use futures::StreamExt;
use lemma_http::{ByteStream, HttpTransport, Redactor};
use serde_json::Value;

use crate::endpoint::Endpoint;
use crate::error;
use crate::event_stream::BoxEventStream;
use crate::model_error::ModelError;

/// Posts `body` to `url` with `endpoint`'s credentials, turns the response into
/// events with `parse`, and hides the API key and the URL userinfo in every
/// error the request, its response body, or its parsed events produce.
pub(crate) async fn post_stream<P, F>(
    transport: &HttpTransport,
    endpoint: &Endpoint,
    url: String,
    headers: Vec<(String, String)>,
    body: Bytes,
    parse: P,
) -> Result<BoxEventStream, ModelError>
where
    P: FnOnce(ByteStream) -> F + Send,
    F: Future<Output = Result<BoxEventStream, ModelError>> + Send,
{
    let redactor = Redactor::new(&url, &endpoint.api_key);
    let stream = transport
        .post_stream(url, headers, body)
        .await
        .map_err(|e| masked(&redactor, error::transport(endpoint.api_format, e)))?;
    let body_redactor = redactor.clone();
    let bytes: ByteStream =
        Box::pin(stream.map(move |item| item.map_err(|e| body_redactor.apply(e))));
    let events = parse(bytes).await.map_err(|e| masked(&redactor, e))?;
    Ok(Box::pin(
        events.map(move |item| item.map_err(|e| masked(&redactor, e))),
    ))
}

/// Gets `url` as JSON with `endpoint`'s credentials, hiding the API key and the
/// URL userinfo in the error a failed request produces.
pub(crate) async fn get_json(
    transport: &HttpTransport,
    endpoint: &Endpoint,
    url: String,
    headers: Vec<(String, String)>,
) -> Result<Value, ModelError> {
    let redactor = Redactor::new(&url, &endpoint.api_key);
    transport
        .get_json(url, headers)
        .await
        .map_err(|e| masked(&redactor, error::transport(endpoint.api_format, e)))
}

fn masked(redactor: &Redactor, error: ModelError) -> ModelError {
    ModelError::new(redactor.apply(error.failure))
}
