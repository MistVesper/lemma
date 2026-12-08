use lemma_core::StopReason;
use lemma_model::{Adapter, BoxEventStream, Endpoint, ModelError, ModelRequest};

use crate::http_transport::HttpTransport;
use crate::{connection, sse};

use super::input;
use super::parser::Parser;

/// Streams via `POST <base_url>/responses`, or the endpoint's `api_path` in
/// place of the path, with a bearer token in stateless encrypted-reasoning mode.
#[derive(Debug)]
pub(crate) struct OpenAiResponses<T> {
    transport: T,
    endpoint: Endpoint,
}

impl<T: HttpTransport> OpenAiResponses<T> {
    pub(crate) fn new(transport: T, endpoint: Endpoint) -> Self {
        Self {
            transport,
            endpoint,
        }
    }
}

impl<T: HttpTransport> Adapter for OpenAiResponses<T> {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let endpoint = &self.endpoint;
        let path = if endpoint.api_path.is_empty() {
            "/responses"
        } else {
            &endpoint.api_path
        };
        let url = format!("{}{}", connection::base_url(endpoint), path);
        let mut body = serde_json::json!({
            "model": req.model,
            "input": input::encode(&req.messages),
            "store": false,
            "include": ["reasoning.encrypted_content"],
            "stream": true,
        });
        if let Some(prompt) = req.system_prompt {
            body["instructions"] = prompt.into();
        }
        if !req.tools.is_empty() {
            body["tools"] = req
                .tools
                .iter()
                .map(|t| {
                    serde_json::json!({
                        "type": "function",
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.parameters,
                    })
                })
                .collect();
        }
        let headers = connection::credential_headers(endpoint);
        let bytes = self.transport.post_stream(url, headers, body).await?;
        Ok(sse::events_from_sse(
            bytes,
            Parser {
                usage: None,
                stop: StopReason::Stop,
                called_tool: false,
                reasoning_streamed: false,
                tools: Vec::new(),
            },
        ))
    }
}
