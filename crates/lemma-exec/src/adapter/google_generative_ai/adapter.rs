use lemma_core::{Adapter, BoxEventStream, Endpoint, ModelError, ModelRequest};

use crate::adapter::http_transport::HttpTransport;
use crate::adapter::{connection, sse, upstream_request};

use super::parser::Parser;
use super::wire_body;

/// Calls `POST <base_url>/v1beta/models/{model}:streamGenerateContent?alt=sse`
/// when `wire.stream == Some(true)` or `:generateContent` otherwise, with an
/// `x-goog-api-key` header.
#[derive(Debug)]
pub(crate) struct GoogleGenerativeAi<T> {
    transport: T,
    endpoint: Endpoint,
}

impl<T: HttpTransport> GoogleGenerativeAi<T> {
    pub(crate) fn new(transport: T, endpoint: Endpoint) -> Self {
        Self {
            transport,
            endpoint,
        }
    }
}

impl<T: HttpTransport> Adapter for GoogleGenerativeAi<T> {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let endpoint = &self.endpoint;
        let streaming = req.wire.stream == Some(true);
        let step = req.step;
        let path = resolve_path(&endpoint.api_path, &req.model, streaming);
        let url = format!("{}{}", connection::base_url(endpoint), path);
        let body = wire_body::serialize_request(&req)?;
        let headers = connection::credential_headers(endpoint);
        upstream_request::post_stream(
            &self.transport,
            endpoint,
            url,
            headers,
            body,
            |bytes| async move {
                if streaming {
                    Ok(sse::events_from_sse(bytes, Parser::new(step)))
                } else {
                    Parser::parse_json(bytes, step).await
                }
            },
        )
        .await
    }
}

fn resolve_path(api_path: &str, model: &str, streaming: bool) -> String {
    if api_path.is_empty() {
        return if streaming {
            format!("/v1beta/models/{model}:streamGenerateContent?alt=sse")
        } else {
            format!("/v1beta/models/{model}:generateContent")
        };
    }
    let replaced = api_path.replace("{model}", model);
    if !streaming {
        return replaced
            .replace(":streamGenerateContent?alt=sse", ":generateContent")
            .replace(":streamGenerateContent", ":generateContent");
    }
    replaced
}
