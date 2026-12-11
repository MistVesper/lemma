#![allow(dead_code)]

use std::sync::{Arc, Mutex, PoisonError};

use futures::{StreamExt, stream};
use lemma_adapter::{ByteStream, HttpConnector, HttpTransport};
use lemma_core::{
    ContentBlock, Message, StopReason, StreamEvent, TextContent, ThinkingContent, ThinkingReplay,
    ToolCall, ToolSpec, Usage,
};
use lemma_model::{
    Adapter, AnthropicOptions, AnthropicRequest, ApiFormat, Connector, Endpoint, GeminiOptions,
    GeminiRequest, ModelError, ModelRequest, OpenaiChatOptions, OpenaiChatRequest,
    OpenaiResponsesOptions, OpenaiResponsesRequest,
};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sent {
    pub(crate) url: String,
    pub(crate) headers: Vec<(String, String)>,
    pub(crate) body: Option<Value>,
}

#[derive(Clone, Default)]
pub(crate) struct ScriptedTransport {
    pub(crate) chunks: Vec<Result<String, String>>,
    pub(crate) listing: Value,
    pub(crate) text: String,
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
}

impl HttpTransport for ScriptedTransport {
    async fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Value,
    ) -> Result<ByteStream, ModelError> {
        self.record(Sent {
            url,
            headers,
            body: Some(body),
        });
        let chunks = self
            .chunks
            .clone()
            .into_iter()
            .map(|chunk| chunk.map(String::into_bytes).map_err(ModelError::new));
        Ok(Box::pin(stream::iter(chunks)))
    }

    async fn get_json(
        &self,
        url: String,
        headers: Vec<(String, String)>,
    ) -> Result<Value, ModelError> {
        self.record(Sent {
            url,
            headers,
            body: None,
        });
        Ok(self.listing.clone())
    }

    async fn get_text(
        &self,
        url: String,
        headers: Vec<(String, String)>,
    ) -> Result<String, ModelError> {
        self.record(Sent {
            url,
            headers,
            body: None,
        });
        Ok(self.text.clone())
    }
}

#[derive(Clone)]
pub(crate) struct RefusingTransport;

impl HttpTransport for RefusingTransport {
    async fn post_stream(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _body: Value,
    ) -> Result<ByteStream, ModelError> {
        Err(ModelError::new("upstream 401: bad key".to_owned()))
    }

    async fn get_json(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
    ) -> Result<Value, ModelError> {
        Err(ModelError::new("upstream 401: bad key".to_owned()))
    }

    async fn get_text(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
    ) -> Result<String, ModelError> {
        Err(ModelError::new("upstream 401: bad key".to_owned()))
    }
}

pub(crate) fn endpoint(api_format: ApiFormat) -> Endpoint {
    Endpoint {
        api_format,
        base_url: String::new(),
        api_path: String::new(),
        models_path: String::new(),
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
    ToolCall {
        id: id.to_owned(),
        name: name.to_owned(),
        arguments,
        replay: None,
    }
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
        openai_chat: OpenaiChatRequest {
            stream_include_usage: true,
            options: OpenaiChatOptions {
                stream: Some(true),
                ..Default::default()
            },
            ..Default::default()
        },
        openai_responses: OpenaiResponsesRequest {
            encrypted_reasoning: true,
            options: OpenaiResponsesOptions {
                stream: Some(true),
                store: Some(false),
                ..Default::default()
            },
            ..Default::default()
        },
        anthropic: AnthropicRequest {
            options: AnthropicOptions {
                stream: Some(true),
                max_tokens: Some(8192),
                ..Default::default()
            },
        },
        gemini: GeminiRequest {
            options: GeminiOptions {
                stream: Some(true),
                ..Default::default()
            },
        },
        ..Default::default()
    }
}

pub(crate) fn ask() -> ModelRequest {
    ModelRequest {
        model: "m".to_owned(),
        messages: vec![user("Hi")],
        openai_chat: OpenaiChatRequest {
            stream_include_usage: true,
            options: OpenaiChatOptions {
                stream: Some(true),
                ..Default::default()
            },
            ..Default::default()
        },
        openai_responses: OpenaiResponsesRequest {
            encrypted_reasoning: true,
            options: OpenaiResponsesOptions {
                stream: Some(true),
                store: Some(false),
                ..Default::default()
            },
            ..Default::default()
        },
        anthropic: AnthropicRequest {
            options: AnthropicOptions {
                stream: Some(true),
                max_tokens: Some(8192),
                ..Default::default()
            },
        },
        gemini: GeminiRequest {
            options: GeminiOptions {
                stream: Some(true),
                ..Default::default()
            },
        },
        ..Default::default()
    }
}

pub(crate) async fn collect(
    transport: &ScriptedTransport,
    endpoint: Endpoint,
    request: ModelRequest,
) -> Result<Vec<StreamEvent>, ModelError> {
    let adapter = HttpConnector::new(transport.clone()).connect(endpoint);
    let events = adapter.stream(request).await?;
    events.collect::<Vec<_>>().await.into_iter().collect()
}

pub(crate) fn done(stop_reason: StopReason, usage: Option<Usage>) -> StreamEvent {
    StreamEvent::Done { stop_reason, usage }
}

pub(crate) fn delta(text: &str) -> StreamEvent {
    StreamEvent::TextDelta {
        delta: text.to_owned(),
    }
}
