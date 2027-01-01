#![allow(dead_code)]

use std::sync::{Arc, Mutex, PoisonError};

use bytes::Bytes;
use futures::{StreamExt, stream};
use lemma_ai::{
    Endpoint, LlmClient, ModelAdapter, ModelError, ModelRequest, ResolvedWireParams, StreamEvent,
};
use lemma_core::{
    ApiFormat, CapabilityKey, ContentBlock, Failure, FailureReason, Message, StopReason,
    TextContent, ThinkingContent, ThinkingReplay, ToolCall, ToolSpec, Usage,
};
use lemma_http::{
    BoxResponse, ByteStream, FakeTransport, HttpTransport, Revalidated, TransportError,
};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sent {
    pub(crate) url: String,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Option<Value>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ScriptedTransport {
    pub(crate) chunks: Vec<Result<String, String>>,
    pub(crate) listing: Value,
    pub(crate) text: String,
    /// A non-2xx answer every request of this transport fails with.
    pub(crate) upstream: Option<(u16, String)>,
    pub(crate) sent: Arc<Mutex<Vec<Sent>>>,
}

impl ScriptedTransport {
    pub(crate) fn streaming(sse: &str) -> Self {
        Self {
            chunks: vec![Ok(sse.to_owned())],
            ..Self::default()
        }
    }

    pub(crate) fn listing(listing: Value) -> Self {
        Self {
            listing,
            ..Self::default()
        }
    }

    pub(crate) fn upstream(status: u16, body: &str) -> Self {
        Self {
            upstream: Some((status, body.to_owned())),
            ..Self::default()
        }
    }

    fn record(&self, sent: Sent) {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(sent);
    }

    pub(crate) fn sent(&self) -> Vec<Sent> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn upstream_error(&self) -> Option<TransportError> {
        self.upstream
            .as_ref()
            .map(|(status, body)| TransportError::Status {
                status: *status,
                body: body.clone(),
            })
    }
}

impl FakeTransport for ScriptedTransport {
    fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Bytes,
    ) -> BoxResponse<'_, ByteStream> {
        Box::pin(async move {
            self.record(Sent {
                url,
                headers,
                body: serde_json::from_slice(&body).ok(),
            });
            if let Some(error) = self.upstream_error() {
                return Err(error);
            }
            let chunks = self.chunks.clone().into_iter().map(|chunk| {
                chunk
                    .map(Bytes::from)
                    .map_err(|detail| Failure::new(FailureReason::ReplyInterrupted, detail))
            });
            let body: ByteStream = Box::pin(stream::iter(chunks));
            Ok(body)
        })
    }

    fn get_json(&self, url: String, headers: Vec<(String, String)>) -> BoxResponse<'_, Value> {
        Box::pin(async move {
            self.record(Sent {
                url,
                headers,
                body: None,
            });
            if let Some(error) = self.upstream_error() {
                return Err(error);
            }
            Ok(self.listing.clone())
        })
    }

    fn get_bytes(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        max_bytes: usize,
    ) -> BoxResponse<'_, Bytes> {
        Box::pin(async move {
            self.record(Sent {
                url,
                headers,
                body: None,
            });
            if let Some(error) = self.upstream_error() {
                return Err(error);
            }
            if self.text.len() > max_bytes {
                return Err(TransportError::Classified(Failure::new(
                    FailureReason::ProviderFailure,
                    format!("response exceeds {max_bytes}-byte limit"),
                )));
            }
            Ok(Bytes::from(self.text.clone()))
        })
    }

    fn get_revalidated(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
        _etag: Option<String>,
    ) -> BoxResponse<'_, Revalidated> {
        Box::pin(async move { Err(refusal()) })
    }
}

#[derive(Debug, Clone)]
pub(crate) struct RefusingTransport;

impl FakeTransport for RefusingTransport {
    fn post_stream(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _body: Bytes,
    ) -> BoxResponse<'_, ByteStream> {
        Box::pin(async move { Err(refusal()) })
    }

    fn get_json(&self, _url: String, _headers: Vec<(String, String)>) -> BoxResponse<'_, Value> {
        Box::pin(async move { Err(refusal()) })
    }

    fn get_bytes(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
    ) -> BoxResponse<'_, Bytes> {
        Box::pin(async move { Err(refusal()) })
    }

    fn get_revalidated(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
        _etag: Option<String>,
    ) -> BoxResponse<'_, Revalidated> {
        Box::pin(async move { Err(refusal()) })
    }
}

fn refusal() -> TransportError {
    TransportError::Status {
        status: 401,
        body: "bad key".to_owned(),
    }
}

/// Asserts the reason of `error` against `expected`, whose detail is ignored.
pub(crate) fn assert_classified(error: &ModelError, expected: &Failure) {
    assert_eq!(
        error.failure.reason, expected.reason,
        "classification of {:?}",
        error.failure.detail
    );
}

pub(crate) fn endpoint(api_format: ApiFormat) -> Endpoint {
    Endpoint {
        api_format,
        base_url: String::new(),
        api_path: String::new(),
        api_key: "key".to_owned(),
    }
}

pub(crate) fn header(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}

pub(crate) fn text(text: &str) -> ContentBlock {
    ContentBlock::Text(TextContent {
        text: text.to_owned(),
    })
}

pub(crate) fn thinking(thinking: &str, replay: Option<ThinkingReplay>) -> ContentBlock {
    ContentBlock::Thinking(ThinkingContent {
        thinking: thinking.to_owned(),
        replay,
        started_at: None,
        finished_at: None,
    })
}

pub(crate) fn call(id: &str, name: &str, arguments: Value) -> ToolCall {
    ToolCall::from_value(id, name, arguments, None)
}

pub(crate) fn tool_result(id: &str, name: &str, output: &str, is_error: bool) -> Message {
    Message::ToolResult {
        tool_call_id: id.to_owned(),
        tool_name: name.to_owned(),
        content: vec![text(output)],
        is_error,
        details: Some(json!({ "ui_only": true })),
        started_at: None,
        finished_at: None,
    }
}

pub(crate) fn assistant(content: Vec<ContentBlock>, stop_reason: StopReason) -> Message {
    Message::Assistant {
        content,
        stop_reason,
        usage: None,
    }
}

pub(crate) fn user(message: &str) -> Message {
    Message::User {
        content: vec![text(message)],
        context_update: None,
    }
}

pub(crate) fn history() -> ModelRequest {
    ModelRequest {
        model: "m".to_owned(),
        system_prompt: Some("Be brief.".to_owned()),
        messages: vec![
            user("Hi"),
            assistant(
                vec![
                    thinking(
                        "plan",
                        Some(ThinkingReplay::Anthropic {
                            signature: "sig".to_owned(),
                        }),
                    ),
                    text("Let me look."),
                    ContentBlock::ToolCall(call("call-1", "read_file", json!({ "path": "a.txt" }))),
                ],
                StopReason::ToolUse,
            ),
            tool_result("call-1", "read_file", r#"{"lines":2}"#, false),
            assistant(
                vec![
                    thinking("retry", None),
                    ContentBlock::ToolCall(call("call-2", "bash", json!({ "command": "ls" }))),
                ],
                StopReason::ToolUse,
            ),
            tool_result("call-2", "bash", "denied", true),
            assistant(vec![text("Done.")], StopReason::Stop),
            user("Thanks"),
        ],
        tools: vec![ToolSpec {
            name: "read_file".to_owned(),
            description: "Reads a file.".to_owned(),
            parameters: json!({ "type": "object" }),
        }],
        capabilities: vec![
            CapabilityKey::StreamIncludeUsage,
            CapabilityKey::EncryptedReasoning,
        ],
        wire: ResolvedWireParams {
            stream: Some(true),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(crate) fn ask() -> ModelRequest {
    ModelRequest {
        model: "m".to_owned(),
        messages: vec![user("Hi")],
        capabilities: vec![
            CapabilityKey::StreamIncludeUsage,
            CapabilityKey::EncryptedReasoning,
        ],
        wire: ResolvedWireParams {
            stream: Some(true),
            ..Default::default()
        },
        ..Default::default()
    }
}

pub(crate) fn connect(transport: impl FakeTransport, endpoint: Endpoint) -> ModelAdapter {
    LlmClient::new(HttpTransport::fake(transport)).connect(endpoint)
}

pub(crate) async fn collect(
    transport: &ScriptedTransport,
    endpoint: Endpoint,
    request: ModelRequest,
) -> Result<Vec<StreamEvent>, ModelError> {
    let adapter = connect(transport.clone(), endpoint);
    let events = adapter.stream(request).await?;
    events.collect::<Vec<_>>().await.into_iter().collect()
}

/// Every item a stream produced, in order: its events and the failure that ended it.
pub(crate) async fn collect_outcomes(
    transport: &ScriptedTransport,
    endpoint: Endpoint,
    request: ModelRequest,
) -> Result<Vec<Result<StreamEvent, ModelError>>, ModelError> {
    let adapter = connect(transport.clone(), endpoint);
    let events = adapter.stream(request).await?;
    Ok(events.collect().await)
}

pub(crate) fn done(stop_reason: StopReason, usage: Option<Usage>) -> StreamEvent {
    StreamEvent::Done { stop_reason, usage }
}

pub(crate) fn delta(text: &str) -> StreamEvent {
    StreamEvent::TextDelta {
        delta: text.to_owned(),
    }
}
