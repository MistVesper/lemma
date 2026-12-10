//! The adapters and model listing through `HttpConnector`, over a transport
//! that records each request and replays a vendor response written in the
//! test.

use std::error::Error;
use std::sync::{Arc, Mutex, PoisonError};

use futures::{StreamExt, stream};
use lemma_adapter::{ByteStream, HttpConnector, HttpTransport};
use lemma_core::{
    ContentBlock, Message, StopReason, StreamEvent, TextContent, ThinkingContent, ThinkingReplay,
    ToolCall, ToolCallReplay, ToolSpec, Usage, WebSearchContent, WebSearchSource,
};
use lemma_model::{
    Adapter, AnthropicCacheControl, AnthropicCacheTtl, AnthropicEffort, AnthropicOptions,
    AnthropicRequest, AnthropicServiceTier, AnthropicSpeed, AnthropicThinkingDisplay,
    AnthropicThinkingType, AnthropicToolChoice, AnthropicWebSearchOptions, ApiFormat, Connector,
    Endpoint, GeminiFunctionCallingMode, GeminiMediaResolution, GeminiOptions, GeminiRequest,
    GeminiServiceTier, GeminiThinkingLevel, ModelError, ModelRequest, OpenaiChatOptions,
    OpenaiChatRequest, OpenaiPromptCacheMode, OpenaiPromptCacheOptions, OpenaiPromptCacheRetention,
    OpenaiPromptCacheTtl, OpenaiReasoningContext, OpenaiReasoningEffort, OpenaiReasoningMode,
    OpenaiReasoningSummary, OpenaiResponsesOptions, OpenaiResponsesPromptCacheOptions,
    OpenaiResponsesPromptCacheTtl, OpenaiResponsesRequest, OpenaiResponsesServiceTier,
    OpenaiSearchContextSize, OpenaiServiceTier, OpenaiThinkingType, OpenaiToolChoice,
    OpenaiVerbosity, OpenaiWebSearchOptions,
};
use serde_json::{Value, json};

#[derive(Debug, Clone, PartialEq)]
struct Sent {
    url: String,
    headers: Vec<(String, String)>,
    body: Option<Value>,
}

#[derive(Clone, Default)]
struct ScriptedTransport {
    chunks: Vec<Result<String, String>>,
    listing: Value,
    text: String,
    sent: Arc<Mutex<Vec<Sent>>>,
}

impl ScriptedTransport {
    fn streaming(sse: &str) -> Self {
        Self {
            chunks: vec![Ok(sse.to_owned())],
            ..Self::default()
        }
    }

    fn listing(listing: Value) -> Self {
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

    fn sent(&self) -> Vec<Sent> {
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
struct RefusingTransport;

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

fn endpoint(api_format: ApiFormat) -> Endpoint {
    Endpoint {
        api_format,
        base_url: String::new(),
        api_path: String::new(),
        models_path: String::new(),
        api_key: "key".to_owned(),
    }
}

fn header(name: &str, value: &str) -> (String, String) {
    (name.to_owned(), value.to_owned())
}

fn text(text: &str) -> ContentBlock {
    ContentBlock::Text(TextContent {
        text: text.to_owned(),
    })
}

fn thinking(thinking: &str, replay: Option<ThinkingReplay>) -> ContentBlock {
    ContentBlock::Thinking(ThinkingContent {
        thinking: thinking.to_owned(),
        replay,
        started_at: None,
        finished_at: None,
    })
}

fn call(id: &str, name: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: id.to_owned(),
        name: name.to_owned(),
        arguments,
        replay: None,
    }
}

fn tool_result(id: &str, name: &str, output: &str, is_error: bool) -> Message {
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

fn assistant(content: Vec<ContentBlock>, stop_reason: StopReason) -> Message {
    Message::Assistant {
        content,
        stop_reason,
        usage: None,
    }
}

fn user(message: &str) -> Message {
    Message::User {
        content: vec![text(message)],
    }
}

fn history() -> ModelRequest {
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

fn ask() -> ModelRequest {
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

async fn collect(
    transport: &ScriptedTransport,
    endpoint: Endpoint,
    request: ModelRequest,
) -> Result<Vec<StreamEvent>, ModelError> {
    let adapter = HttpConnector::new(transport.clone()).connect(endpoint);
    let events = adapter.stream(request).await?;
    events.collect::<Vec<_>>().await.into_iter().collect()
}

fn done(stop_reason: StopReason, usage: Option<Usage>) -> StreamEvent {
    StreamEvent::Done { stop_reason, usage }
}

fn delta(text: &str) -> StreamEvent {
    StreamEvent::TextDelta {
        delta: text.to_owned(),
    }
}

#[tokio::test]
async fn openai_sends_history_tools_and_a_bearer_token() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("data: [DONE]\n\n");

    let events = collect(&transport, endpoint(ApiFormat::OpenAiCompatible), history()).await?;

    let call_1 = json!({ "id": "call-1", "type": "function",
        "function": { "name": "read_file", "arguments": r#"{"path":"a.txt"}"# } });
    let call_2 = json!({ "id": "call-2", "type": "function",
        "function": { "name": "bash", "arguments": r#"{"command":"ls"}"# } });
    assert_eq!(
        transport.sent(),
        [Sent {
            url: "https://api.openai.com/v1/chat/completions".to_owned(),
            headers: vec![header("authorization", "Bearer key")],
            body: Some(json!({
                "model": "m",
                "messages": [
                    { "role": "system", "content": "Be brief." },
                    { "role": "user", "content": "Hi" },
                    { "role": "assistant", "content": "Let me look.", "tool_calls": [call_1] },
                    { "role": "tool", "tool_call_id": "call-1", "content": r#"{"lines":2}"# },
                    { "role": "assistant", "content": "", "tool_calls": [call_2] },
                    { "role": "tool", "tool_call_id": "call-2", "content": "denied" },
                    { "role": "assistant", "content": "Done." },
                    { "role": "user", "content": "Thanks" },
                ],
                "stream": true,
                "stream_options": { "include_usage": true },
                "tools": [{ "type": "function", "function": {
                    "name": "read_file",
                    "description": "Reads a file.",
                    "parameters": { "type": "object" },
                } }],
            })),
        }],
        "request"
    );
    assert_eq!(events, [done(StopReason::Stop, None)], "events");
    Ok(())
}

#[tokio::test]
async fn anthropic_replays_signed_thinking_and_tool_blocks() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("data: {\"type\":\"message_stop\"}\n\n");

    let events = collect(&transport, endpoint(ApiFormat::Anthropic), history()).await?;

    assert_eq!(
        transport.sent(),
        [Sent {
            url: "https://api.anthropic.com/v1/messages".to_owned(),
            headers: vec![
                header("anthropic-version", "2023-06-01"),
                header("x-api-key", "key"),
            ],
            body: Some(json!({
                "model": "m",
                "max_tokens": 8192,
                "system": "Be brief.",
                "messages": [
                    { "role": "user", "content": "Hi" },
                    { "role": "assistant", "content": [
                        { "type": "thinking", "thinking": "plan", "signature": "sig" },
                        { "type": "text", "text": "Let me look." },
                        { "type": "tool_use", "id": "call-1", "name": "read_file",
                          "input": { "path": "a.txt" } },
                    ] },
                    { "role": "user", "content": [{ "type": "tool_result",
                        "tool_use_id": "call-1", "content": r#"{"lines":2}"#, "is_error": false }] },
                    { "role": "assistant", "content": [
                        { "type": "tool_use", "id": "call-2", "name": "bash",
                          "input": { "command": "ls" } },
                    ] },
                    { "role": "user", "content": [{ "type": "tool_result",
                        "tool_use_id": "call-2", "content": "denied", "is_error": true }] },
                    { "role": "assistant", "content": "Done." },
                    { "role": "user", "content": "Thanks" },
                ],
                "stream": true,
                "tools": [{
                    "name": "read_file",
                    "description": "Reads a file.",
                    "input_schema": { "type": "object" },
                }],
            })),
        }],
        "request"
    );
    assert_eq!(events, [done(StopReason::Stop, None)], "events");
    Ok(())
}

#[tokio::test]
async fn gemini_sends_function_calls_and_responses() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("");

    let events = collect(&transport, endpoint(ApiFormat::Gemini), history()).await?;

    assert_eq!(
        transport.sent(),
        [Sent {
            url: "https://generativelanguage.googleapis.com/v1beta/models/m:streamGenerateContent?alt=sse"
                .to_owned(),
            headers: vec![header("x-goog-api-key", "key")],
            body: Some(json!({
                "systemInstruction": { "parts": [{ "text": "Be brief." }] },
                "contents": [
                    { "role": "user", "parts": [{ "text": "Hi" }] },
                    { "role": "model", "parts": [
                        { "text": "Let me look." },
                        { "functionCall": { "name": "read_file", "args": { "path": "a.txt" } } },
                    ] },
                    { "role": "user", "parts": [{ "functionResponse": {
                        "name": "read_file", "response": { "lines": 2 } } }] },
                    { "role": "model", "parts": [
                        { "functionCall": { "name": "bash", "args": { "command": "ls" } } },
                    ] },
                    { "role": "user", "parts": [{ "functionResponse": {
                        "name": "bash", "response": { "text": "denied" } } }] },
                    { "role": "model", "parts": [{ "text": "Done." }] },
                    { "role": "user", "parts": [{ "text": "Thanks" }] },
                ],
                "tools": [{ "functionDeclarations": [{
                    "name": "read_file",
                    "description": "Reads a file.",
                    "parameters": { "type": "object" },
                }] }],
            })),
        }],
        "request"
    );
    assert_eq!(events, [done(StopReason::Stop, None)], "events");
    Ok(())
}

#[tokio::test]
async fn base_url_and_api_path_override_the_vendor_defaults() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            ApiFormat::OpenAiCompatible,
            "/v2/chat",
            "https://proxy.example/api/v2/chat",
            Vec::new(),
        ),
        (
            ApiFormat::OpenAiResponses,
            "/v2/responses",
            "https://proxy.example/api/v2/responses",
            Vec::new(),
        ),
        (
            ApiFormat::Anthropic,
            "/messages",
            "https://proxy.example/api/messages",
            vec![header("anthropic-version", "2023-06-01")],
        ),
        (
            ApiFormat::Gemini,
            "/models/{model}:stream",
            "https://proxy.example/api/models/m:stream",
            Vec::new(),
        ),
    ];
    for (api_format, api_path, url, headers) in cases {
        let transport = ScriptedTransport::streaming("");
        let endpoint = Endpoint {
            base_url: "https://proxy.example/api/".to_owned(),
            api_path: api_path.to_owned(),
            api_key: String::new(),
            ..endpoint(api_format)
        };

        collect(&transport, endpoint, ask()).await?;

        let sent = transport.sent();
        assert_eq!(
            sent.iter()
                .map(|s| (s.url.as_str(), s.headers.clone()))
                .collect::<Vec<_>>(),
            [(url, headers)],
            "{api_format:?} request target"
        );
        assert!(
            sent.iter()
                .all(|s| s.body.as_ref().is_some_and(|b| b.get("tools").is_none())),
            "{api_format:?} sends no tools when none are offered"
        );
    }
    Ok(())
}

#[tokio::test]
async fn openai_closes_open_blocks_when_the_stream_ends_without_done() -> Result<(), Box<dyn Error>>
{
    let sse = concat!(
        ": keep-alive\r\n",
        "data: {\"choices\":[{\"delta\":{\"reasoning\":\"hmm\"}}]}\r\n\r\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"Let me\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",",
        "\"function\":{\"name\":\"bash\",\"arguments\":\"{\\\"command\\\":\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,",
        "\"function\":{\"arguments\":\"\\\"ls\\\"}\"}}]}}]}\n\n",
        "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":4}}",
    );
    let transport = ScriptedTransport::streaming(sse);

    let events = collect(&transport, endpoint(ApiFormat::OpenAiCompatible), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "hmm".to_owned()
            },
            StreamEvent::ThinkingEnd { replay: None },
            StreamEvent::TextStart,
            delta("Let me"),
            StreamEvent::TextEnd,
            StreamEvent::ToolCallStart {
                id: "c1".to_owned(),
                name: "bash".to_owned()
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"command":"#.to_owned()
            },
            StreamEvent::ToolCallDelta {
                delta: r#""ls"}"#.to_owned()
            },
            StreamEvent::ToolCallEnd {
                call: call("c1", "bash", json!({ "command": "ls" }))
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 3,
                    output: 4
                })
            ),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_ignores_unknown_and_empty_stream_parts() -> Result<(), Box<dyn Error>> {
    let lines = [
        r#"{"type":"message_start","message":{}}"#,
        r#"{"type":"message_start","message":{"usage":{"input_tokens":5}}}"#,
        r#"{"type":"ping"}"#,
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"redacted_thinking"}}"#,
        r#"{"type":"content_block_stop","index":0}"#,
        r#"{"type":"content_block_start","index":1}"#,
        r#"{"type":"content_block_start","index":1,"content_block":{"type":"thinking"}}"#,
        r#"{"type":"content_block_delta","index":1,"delta":{"type":"thinking_delta","thinking":""}}"#,
        r#"{"type":"content_block_delta","index":1,"delta":{"type":"thinking_delta","thinking":"hm"}}"#,
        r#"{"type":"content_block_delta","index":1,"delta":{"type":"signature_delta"}}"#,
        r#"{"type":"content_block_delta","index":1,"delta":{"type":"input_json_delta","partial_json":"{}"}}"#,
        r#"{"type":"content_block_stop","index":1}"#,
        r#"{"type":"content_block_delta","index":2}"#,
        r#"{"type":"content_block_start","index":2,"content_block":{"type":"text"}}"#,
        r#"{"type":"content_block_delta","index":2,"delta":{"type":"text_delta","text":""}}"#,
        r#"{"type":"content_block_delta","index":2,"delta":{"type":"citations_delta"}}"#,
        r#"{"type":"content_block_delta","index":2,"delta":{"type":"text_delta","text":"Hi"}}"#,
        r#"{"type":"content_block_stop","index":2}"#,
        r#"{"type":"content_block_start","index":3,"content_block":{"type":"tool_use","id":"t1","name":"bash"}}"#,
        r#"{"type":"content_block_delta","index":3,"delta":{"type":"input_json_delta","partial_json":""}}"#,
        r#"{"type":"content_block_delta","index":3,"delta":{"type":"input_json_delta","partial_json":"{\"command\":\"ls\"}"}}"#,
        r#"{"type":"content_block_stop","index":3}"#,
        r#"{"type":"message_delta","delta":{}}"#,
    ];
    let sse: String = lines
        .iter()
        .map(|line| format!("data: {line}\n\n"))
        .collect();
    let transport = ScriptedTransport::streaming(&sse);

    let events = collect(&transport, endpoint(ApiFormat::Anthropic), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "hm".to_owned()
            },
            StreamEvent::ThinkingEnd { replay: None },
            StreamEvent::TextStart,
            delta("Hi"),
            StreamEvent::TextEnd,
            StreamEvent::ToolCallStart {
                id: "t1".to_owned(),
                name: "bash".to_owned()
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"command":"ls"}"#.to_owned()
            },
            StreamEvent::ToolCallEnd {
                call: call("t1", "bash", json!({ "command": "ls" }))
            },
            done(
                StopReason::Stop,
                Some(Usage {
                    input: 5,
                    output: 0
                })
            ),
        ],
        "events of a stream cut before message_stop"
    );
    Ok(())
}

#[tokio::test]
async fn an_anthropic_error_event_fails_the_stream_with_its_message() -> Result<(), Box<dyn Error>>
{
    let transport = ScriptedTransport::streaming(
        "data: {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}\n\n",
    );

    let result = collect(&transport, endpoint(ApiFormat::Anthropic), ask()).await;

    assert_eq!(
        result.map_err(|e| e.to_string()),
        Err("anthropic error: Overloaded".to_owned()),
        "stream result"
    );
    Ok(())
}

#[tokio::test]
async fn gemini_maps_the_finish_reason_of_a_text_answer() -> Result<(), Box<dyn Error>> {
    for (reason, stop_reason) in [
        ("MAX_TOKENS", StopReason::Length),
        ("STOP", StopReason::Stop),
    ] {
        let sse = format!(
            "data: {}\n\ndata: {}\n\n",
            r#"{"candidates":[{"content":{"parts":[{"text":"","thought":true},{"text":"Hi"}]}}]}"#,
            json!({
                "candidates": [{
                    "content": { "parts": [{ "text": " there" }, { "text": "" }] },
                    "finishReason": reason,
                }],
                "usageMetadata": { "candidatesTokenCount": 7 },
            }),
        );
        let transport = ScriptedTransport::streaming(&sse);

        let events = collect(&transport, endpoint(ApiFormat::Gemini), ask()).await?;

        assert_eq!(
            events,
            [
                StreamEvent::TextStart,
                delta("Hi"),
                delta(" there"),
                StreamEvent::TextEnd,
                done(
                    stop_reason,
                    Some(Usage {
                        input: 0,
                        output: 7
                    })
                ),
            ],
            "{reason} events"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_malformed_payload_fails_the_stream() -> Result<(), Box<dyn Error>> {
    for (api_format, expected) in [
        (ApiFormat::OpenAiCompatible, "bad chunk: "),
        (ApiFormat::OpenAiResponses, "bad event: "),
        (ApiFormat::Anthropic, "bad event: "),
        (ApiFormat::Gemini, "bad chunk: "),
    ] {
        let transport = ScriptedTransport::streaming("data: {not json\n\n");

        let result = collect(&transport, endpoint(api_format), ask()).await;

        let Err(error) = result else {
            return Err(format!("{api_format:?} accepted a malformed payload").into());
        };
        assert!(
            error.message.starts_with(expected),
            "{api_format:?}: {error}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_refused_request_fails_before_streaming() -> Result<(), Box<dyn Error>> {
    for api_format in [
        ApiFormat::OpenAiCompatible,
        ApiFormat::OpenAiResponses,
        ApiFormat::Anthropic,
        ApiFormat::Gemini,
    ] {
        let adapter = HttpConnector::new(RefusingTransport).connect(endpoint(api_format));

        let result = adapter.stream(ask()).await;

        assert_eq!(
            result.err().map(|e| e.message),
            Some("upstream 401: bad key".to_owned()),
            "{api_format:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_transport_failure_mid_stream_fails_the_stream() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport {
        chunks: vec![
            Ok("data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\n".to_owned()),
            Err("connection reset".to_owned()),
        ],
        ..ScriptedTransport::default()
    };
    let adapter = HttpConnector::new(transport).connect(endpoint(ApiFormat::OpenAiCompatible));

    let events: Vec<_> = adapter.stream(ask()).await?.collect().await;

    let outcomes: Vec<Result<StreamEvent, String>> = events
        .into_iter()
        .map(|e| e.map_err(|e| e.message))
        .collect();
    assert_eq!(
        outcomes,
        [
            Ok(StreamEvent::TextStart),
            Ok(delta("Hi")),
            Err("connection reset".to_owned()),
        ],
        "events before the failure, then the failure"
    );
    Ok(())
}

#[tokio::test]
async fn models_are_listed_from_each_vendor_format() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            Endpoint {
                api_key: String::new(),
                ..endpoint(ApiFormat::OpenAiCompatible)
            },
            json!({ "data": [{ "id": "gpt-x" }] }),
            "https://api.openai.com/v1/models",
            Vec::new(),
            vec!["gpt-x"],
        ),
        (
            endpoint(ApiFormat::OpenAiResponses),
            json!({ "data": [{ "id": "gpt-5" }] }),
            "https://api.openai.com/v1/models",
            vec![header("authorization", "Bearer key")],
            vec!["gpt-5"],
        ),
        (
            Endpoint {
                base_url: "https://api.anthropic.com/".to_owned(),
                ..endpoint(ApiFormat::Anthropic)
            },
            json!({ "data": [{ "id": "claude-x" }] }),
            "https://api.anthropic.com/v1/models",
            vec![
                header("anthropic-version", "2023-06-01"),
                header("x-api-key", "key"),
            ],
            vec!["claude-x"],
        ),
        (
            Endpoint {
                models_path: "/v1/models".to_owned(),
                ..endpoint(ApiFormat::Gemini)
            },
            json!({ "models": [{ "name": "models/gemini-x" }, { "name": "tuned" }] }),
            "https://generativelanguage.googleapis.com/v1/models",
            vec![header("x-goog-api-key", "key")],
            vec!["gemini-x", "tuned"],
        ),
    ];
    for (endpoint, listing, url, headers, expected) in cases {
        let api_format = endpoint.api_format;
        let transport = ScriptedTransport::listing(listing);

        let models = HttpConnector::new(transport.clone())
            .list_models(endpoint)
            .await?;

        assert_eq!(models, expected, "{api_format:?} models");
        assert_eq!(
            transport.sent(),
            [Sent {
                url: url.to_owned(),
                headers,
                body: None,
            }],
            "{api_format:?} request"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_model_list_in_another_format_is_rejected() -> Result<(), Box<dyn Error>> {
    for api_format in [ApiFormat::OpenAiCompatible, ApiFormat::Gemini] {
        let transport = ScriptedTransport::listing(json!({ "items": [] }));

        let result = HttpConnector::new(transport)
            .list_models(endpoint(api_format))
            .await;

        let Err(error) = result else {
            return Err(format!("{api_format:?} accepted an unknown list format").into());
        };
        assert!(
            error.message.starts_with("bad model list: "),
            "{api_format:?}: {error}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn anthropic_streams_signed_thinking_text_and_a_tool_call() -> Result<(), Box<dyn Error>> {
    let sse = "\
event: message_start\n\
data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":25,\"output_tokens\":1}}}\n\
event: content_block_start\n\
data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"thinking\",\"thinking\":\"\"}}\n\
event: content_block_delta\n\
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"thinking_delta\",\"thinking\":\"让我想想\"}}\n\
event: content_block_delta\n\
data: {\"type\":\"content_block_delta\",\"index\":0,\"delta\":{\"type\":\"signature_delta\",\"signature\":\"sig_abc\"}}\n\
event: content_block_stop\n\
data: {\"type\":\"content_block_stop\",\"index\":0}\n\
event: content_block_start\n\
data: {\"type\":\"content_block_start\",\"index\":1,\"content_block\":{\"type\":\"text\",\"text\":\"\"}}\n\
event: content_block_delta\n\
data: {\"type\":\"content_block_delta\",\"index\":1,\"delta\":{\"type\":\"text_delta\",\"text\":\"答案\"}}\n\
event: content_block_stop\n\
data: {\"type\":\"content_block_stop\",\"index\":1}\n\
event: content_block_start\n\
data: {\"type\":\"content_block_start\",\"index\":2,\"content_block\":{\"type\":\"tool_use\",\"id\":\"toolu_1\",\"name\":\"get_weather\"}}\n\
event: content_block_delta\n\
data: {\"type\":\"content_block_delta\",\"index\":2,\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"city\\\": \\\"北京\\\"}\"}}\n\
event: content_block_stop\n\
data: {\"type\":\"content_block_stop\",\"index\":2}\n\
event: message_delta\n\
data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"tool_use\"},\"usage\":{\"output_tokens\":40}}\n\
event: message_stop\n\
data: {\"type\":\"message_stop\"}\n";
    let transport = ScriptedTransport::streaming(sse);

    let events = collect(&transport, endpoint(ApiFormat::Anthropic), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "让我想想".to_owned()
            },
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::Anthropic {
                    signature: "sig_abc".to_owned(),
                }),
            },
            StreamEvent::TextStart,
            delta("答案"),
            StreamEvent::TextEnd,
            StreamEvent::ToolCallStart {
                id: "toolu_1".to_owned(),
                name: "get_weather".to_owned()
            },
            StreamEvent::ToolCallDelta {
                delta: "{\"city\": \"北京\"}".to_owned()
            },
            StreamEvent::ToolCallEnd {
                call: call("toolu_1", "get_weather", json!({ "city": "北京" }))
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 25,
                    output: 40
                })
            ),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_maps_its_stop_reasons() -> Result<(), Box<dyn Error>> {
    for (reason, stop_reason) in [
        ("max_tokens", StopReason::Length),
        ("end_turn", StopReason::Stop),
    ] {
        let sse = format!(
            "data: {}\n\ndata: {{\"type\":\"message_stop\"}}\n\n",
            json!({ "type": "message_delta", "delta": { "stop_reason": reason } }),
        );
        let transport = ScriptedTransport::streaming(&sse);

        let events = collect(&transport, endpoint(ApiFormat::Anthropic), ask()).await?;

        assert_eq!(events, [done(stop_reason, None)], "{reason}");
    }
    Ok(())
}

#[tokio::test]
async fn openai_streams_text_and_reports_usage() -> Result<(), Box<dyn Error>> {
    let sse = "\
data: {\"choices\":[{\"delta\":{\"content\":\"你好\"},\"finish_reason\":null}]}\n\
data: {\"choices\":[{\"delta\":{\"content\":\"世界\"},\"finish_reason\":null}]}\n\
data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\
data: {\"choices\":[],\"usage\":{\"prompt_tokens\":10,\"completion_tokens\":4}}\n\
data: [DONE]\n";
    let transport = ScriptedTransport::streaming(sse);

    let events = collect(&transport, endpoint(ApiFormat::OpenAiCompatible), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::TextStart,
            delta("你好"),
            delta("世界"),
            StreamEvent::TextEnd,
            done(
                StopReason::Stop,
                Some(Usage {
                    input: 10,
                    output: 4
                })
            ),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_streams_reasoning_text_and_a_tool_call() -> Result<(), Box<dyn Error>> {
    let sse = "\
data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"让我\"},\"finish_reason\":null}]}\n\
data: {\"choices\":[{\"delta\":{\"reasoning\":\"想想\"},\"finish_reason\":null}]}\n\
data: {\"choices\":[{\"delta\":{\"content\":\"答案\"},\"finish_reason\":null}]}\n\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"function\":{\"name\":\"get_weather\",\"arguments\":\"\"}}]},\"finish_reason\":null}]}\n\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"{\\\"city\\\":\"}}]},\"finish_reason\":null}]}\n\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"\\\"北京\\\"}\"}}]},\"finish_reason\":null}]}\n\
data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"tool_calls\"}]}\n\
data: [DONE]\n";
    let transport = ScriptedTransport::streaming(sse);

    let events = collect(&transport, endpoint(ApiFormat::OpenAiCompatible), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "让我".to_owned()
            },
            StreamEvent::ThinkingDelta {
                delta: "想想".to_owned()
            },
            StreamEvent::ThinkingEnd { replay: None },
            StreamEvent::TextStart,
            delta("答案"),
            StreamEvent::TextEnd,
            StreamEvent::ToolCallStart {
                id: "call_1".to_owned(),
                name: "get_weather".to_owned()
            },
            StreamEvent::ToolCallDelta {
                delta: "{\"city\":".to_owned()
            },
            StreamEvent::ToolCallDelta {
                delta: "\"北京\"}".to_owned()
            },
            StreamEvent::ToolCallEnd {
                call: call("call_1", "get_weather", json!({ "city": "北京" }))
            },
            done(StopReason::ToolUse, None),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_treats_a_stop_with_tool_calls_as_tool_use() -> Result<(), Box<dyn Error>> {
    let sse = "\
data: {\"choices\":[{\"delta\":{\"content\":\"I'll run it.\"}}]}\n\
data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"call_1\",\"function\":{\"name\":\"bash\",\"arguments\":\"{\\\"command\\\":\\\"ls\\\"}\"}}]}}]}\n\
data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\
data: [DONE]\n";
    let transport = ScriptedTransport::streaming(sse);

    let events = collect(&transport, endpoint(ApiFormat::OpenAiCompatible), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::TextStart,
            delta("I'll run it."),
            StreamEvent::TextEnd,
            StreamEvent::ToolCallStart {
                id: "call_1".to_owned(),
                name: "bash".to_owned()
            },
            StreamEvent::ToolCallDelta {
                delta: "{\"command\":\"ls\"}".to_owned()
            },
            StreamEvent::ToolCallEnd {
                call: call("call_1", "bash", json!({ "command": "ls" }))
            },
            done(StopReason::ToolUse, None),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_reports_tool_use_when_the_stream_ends_without_done() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(concat!(
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",",
        "\"function\":{\"name\":\"bash\",\"arguments\":\"{\\\"command\\\":\\\"ls\\\"}\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}]}\n\n",
    ));

    let events = collect(&transport, endpoint(ApiFormat::OpenAiCompatible), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::ToolCallStart {
                id: "c1".to_owned(),
                name: "bash".to_owned()
            },
            StreamEvent::ToolCallDelta {
                delta: "{\"command\":\"ls\"}".to_owned()
            },
            StreamEvent::ToolCallEnd {
                call: call("c1", "bash", json!({ "command": "ls" }))
            },
            done(StopReason::ToolUse, None),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_reads_the_finish_reason_of_a_chunk_that_also_carries_usage()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(concat!(
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",",
        "\"function\":{\"name\":\"bash\",\"arguments\":\"{\\\"command\\\":\\\"ls\\\"}\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],",
        "\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":4}}\n\n",
        "data: [DONE]\n\n",
    ));

    let events = collect(&transport, endpoint(ApiFormat::OpenAiCompatible), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::ToolCallStart {
                id: "c1".to_owned(),
                name: "bash".to_owned()
            },
            StreamEvent::ToolCallDelta {
                delta: "{\"command\":\"ls\"}".to_owned()
            },
            StreamEvent::ToolCallEnd {
                call: call("c1", "bash", json!({ "command": "ls" }))
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 3,
                    output: 4
                })
            ),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_keeps_the_raw_arguments_of_a_call_cut_off_by_the_length_limit()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(concat!(
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",",
        "\"function\":{\"name\":\"bash\",\"arguments\":\"{\\\"comm\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"finish_reason\":\"length\"}]}\n\n",
        "data: [DONE]\n\n",
    ));

    let events = collect(&transport, endpoint(ApiFormat::OpenAiCompatible), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::ToolCallStart {
                id: "c1".to_owned(),
                name: "bash".to_owned()
            },
            StreamEvent::ToolCallDelta {
                delta: "{\"comm".to_owned()
            },
            StreamEvent::ToolCallEnd {
                call: call("c1", "bash", json!("{\"comm"))
            },
            done(StopReason::Length, None),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_keeps_argument_fragments_sent_before_the_call_name() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(concat!(
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",",
        "\"function\":{\"arguments\":\"{\\\"command\\\":\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,",
        "\"function\":{\"name\":\"bash\",\"arguments\":\"\\\"ls\\\"}\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"finish_reason\":\"tool_calls\"}]}\n\n",
        "data: [DONE]\n\n",
    ));

    let events = collect(&transport, endpoint(ApiFormat::OpenAiCompatible), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::ToolCallStart {
                id: "c1".to_owned(),
                name: "bash".to_owned()
            },
            StreamEvent::ToolCallDelta {
                delta: "\"ls\"}".to_owned()
            },
            StreamEvent::ToolCallEnd {
                call: call("c1", "bash", json!({ "command": "ls" }))
            },
            done(StopReason::ToolUse, None),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn text_is_closed_before_reasoning_that_follows_it() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(concat!(
        "data: {\"choices\":[{\"delta\":{\"content\":\"A\"}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"B\"}}]}\n\n",
    ));

    let events = collect(&transport, endpoint(ApiFormat::OpenAiCompatible), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::TextStart,
            delta("A"),
            StreamEvent::TextEnd,
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "B".to_owned()
            },
            StreamEvent::ThinkingEnd { replay: None },
            done(StopReason::Stop, None),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn gemini_streams_signed_thoughts_text_and_a_function_call() -> Result<(), Box<dyn Error>> {
    let sse = "\
data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"想想\",\"thought\":true}]}}]}\n\
data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"一下\",\"thought\":true,\"thoughtSignature\":\"sig_xyz\"}]}}]}\n\
data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"答案\"}]}}]}\n\
data: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"name\":\"get_weather\",\"args\":{\"city\":\"北京\"}}}]},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":5,\"candidatesTokenCount\":10}}\n";
    let transport = ScriptedTransport::streaming(sse);

    let events = collect(&transport, endpoint(ApiFormat::Gemini), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "想想".to_owned()
            },
            StreamEvent::ThinkingDelta {
                delta: "一下".to_owned()
            },
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::Gemini {
                    thought_signature: "sig_xyz".to_owned(),
                }),
            },
            StreamEvent::TextStart,
            delta("答案"),
            StreamEvent::TextEnd,
            StreamEvent::ToolCallStart {
                id: "call_0".to_owned(),
                name: "get_weather".to_owned()
            },
            StreamEvent::ToolCallEnd {
                call: call("call_0", "get_weather", json!({ "city": "北京" }))
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 5,
                    output: 10
                })
            ),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn gemini_closes_a_thought_left_open_at_the_end_of_the_stream() -> Result<(), Box<dyn Error>>
{
    let transport = ScriptedTransport::streaming(
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"hm\",\"thought\":true}]}}]}\n\n",
    );

    let events = collect(&transport, endpoint(ApiFormat::Gemini), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "hm".to_owned()
            },
            StreamEvent::ThinkingEnd { replay: None },
            done(StopReason::Stop, None),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_replays_reasoning_content_on_active_turn_tool_calls_only()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("data: [DONE]\n\n");
    let req = ModelRequest {
        model: "deepseek-v4-pro".to_owned(),
        system_prompt: None,
        messages: vec![
            user("Earlier"),
            assistant(
                vec![
                    thinking("old thought", None),
                    ContentBlock::ToolCall(call("c0", "bash", json!({}))),
                ],
                StopReason::ToolUse,
            ),
            tool_result("c0", "bash", "ok", false),
            assistant(vec![text("Earlier done")], StopReason::Stop),
            user("Now"),
            assistant(
                vec![
                    thinking("step 1 ", None),
                    thinking(
                        "ignored foreign",
                        Some(ThinkingReplay::Gemini {
                            thought_signature: "g_sig".to_owned(),
                        }),
                    ),
                    thinking("step 2", None),
                    ContentBlock::ToolCall(call("c1", "read_file", json!({ "path": "a.txt" }))),
                ],
                StopReason::ToolUse,
            ),
            tool_result("c1", "read_file", "contents", false),
        ],
        openai_chat: OpenaiChatRequest {
            options: OpenaiChatOptions {
                stream: Some(true),
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };

    collect(&transport, endpoint(ApiFormat::OpenAiCompatible), req).await?;

    let sent = transport.sent();
    let msgs = &sent[0].body.as_ref().ok_or("missing body")?["messages"];
    assert_eq!(
        msgs[1].get("reasoning_content"),
        None,
        "prior turn clears reasoning_content"
    );
    assert_eq!(
        msgs[5]["reasoning_content"], "step 1 step 2",
        "active tool loop preserves unsigned reasoning_content"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_streams_encrypted_reasoning_text_and_a_function_call()
-> Result<(), Box<dyn Error>> {
    let lines = [
        r#"{"type":"response.created","response":{"id":"resp_1","status":"in_progress"}}"#,
        r#"{"type":"response.output_item.added","output_index":0,"item":{"type":"reasoning","id":"rs_1"}}"#,
        r#"{"type":"response.reasoning_summary_text.delta","output_index":0,"delta":"Inspecting "}"#,
        r#"{"type":"response.reasoning_summary_text.delta","output_index":0,"delta":"files"}"#,
        r#"{"type":"response.output_item.done","output_index":0,"item":{"type":"reasoning","id":"rs_1","encrypted_content":"enc_abc","summary":[{"type":"summary_text","text":"Inspecting files"}]}}"#,
        r#"{"type":"response.output_text.delta","output_index":1,"delta":"Checking."}"#,
        r#"{"type":"response.output_item.added","output_index":2,"item":{"type":"function_call","id":"fc_1","call_id":"call_1","name":"read_file","arguments":""}}"#,
        r#"{"type":"response.function_call_arguments.delta","output_index":2,"item_id":"fc_1","delta":"{\"path\":"}"#,
        r#"{"type":"response.function_call_arguments.delta","output_index":2,"item_id":"fc_1","delta":"\"a.txt\"}"}"#,
        r#"{"type":"response.output_item.done","output_index":2,"item":{"type":"function_call","id":"fc_1","call_id":"call_1","name":"read_file","arguments":"{\"path\":\"a.txt\"}"}}"#,
        r#"{"type":"response.completed","response":{"status":"completed","usage":{"input_tokens":18,"output_tokens":32}}}"#,
        "[DONE]",
    ];
    let sse: String = lines.iter().map(|l| format!("data: {l}\n\n")).collect();
    let transport = ScriptedTransport::streaming(&sse);

    let events = collect(&transport, endpoint(ApiFormat::OpenAiResponses), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "Inspecting ".to_owned(),
            },
            StreamEvent::ThinkingDelta {
                delta: "files".to_owned(),
            },
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::OpenAiResponses {
                    id: "rs_1".to_owned(),
                    encrypted_content: Some("enc_abc".to_owned()),
                }),
            },
            StreamEvent::TextStart,
            delta("Checking."),
            StreamEvent::TextEnd,
            StreamEvent::ToolCallStart {
                id: "call_1".to_owned(),
                name: "read_file".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: "{\"path\":".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: "\"a.txt\"}".to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: ToolCall {
                    id: "call_1".to_owned(),
                    name: "read_file".to_owned(),
                    arguments: json!({ "path": "a.txt" }),
                    replay: Some(ToolCallReplay::OpenAiResponses {
                        item_id: "fc_1".to_owned(),
                    }),
                },
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 18,
                    output: 32,
                }),
            ),
        ],
        "responses stream events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_replays_its_own_reasoning_items_and_omits_foreign_signatures()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(
        "data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\"}}\n\n",
    );
    let req = ModelRequest {
        model: "gpt-5".to_owned(),
        system_prompt: Some("Be precise.".to_owned()),
        messages: vec![
            user("Hi"),
            assistant(
                vec![
                    thinking(
                        "summary",
                        Some(ThinkingReplay::OpenAiResponses {
                            id: "rs_1".to_owned(),
                            encrypted_content: Some("enc_1".to_owned()),
                        }),
                    ),
                    thinking(
                        "claude thought",
                        Some(ThinkingReplay::Anthropic {
                            signature: "anth_sig".to_owned(),
                        }),
                    ),
                    text("Looking."),
                    ContentBlock::ToolCall(ToolCall {
                        id: "call_1".to_owned(),
                        name: "read_file".to_owned(),
                        arguments: json!({ "path": "a.txt" }),
                        replay: Some(ToolCallReplay::OpenAiResponses {
                            item_id: "fc_1".to_owned(),
                        }),
                    }),
                ],
                StopReason::ToolUse,
            ),
            tool_result("call_1", "read_file", "hello", false),
        ],
        tools: vec![ToolSpec {
            name: "read_file".to_owned(),
            description: "Reads a file.".to_owned(),
            parameters: json!({ "type": "object" }),
        }],
        openai_responses: OpenaiResponsesRequest {
            encrypted_reasoning: true,
            options: OpenaiResponsesOptions {
                stream: Some(true),
                store: Some(false),
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };

    collect(&transport, endpoint(ApiFormat::OpenAiResponses), req).await?;

    assert_eq!(
        transport.sent(),
        [Sent {
            url: "https://api.openai.com/v1/responses".to_owned(),
            headers: vec![header("authorization", "Bearer key")],
            body: Some(json!({
                "model": "gpt-5",
                "instructions": "Be precise.",
                "store": false,
                "include": ["reasoning.encrypted_content"],
                "stream": true,
                "input": [
                    { "role": "user", "content": "Hi" },
                    {
                        "type": "reasoning",
                        "id": "rs_1",
                        "summary": [{ "type": "summary_text", "text": "summary" }],
                        "encrypted_content": "enc_1",
                    },
                    {
                        "type": "message",
                        "role": "assistant",
                        "content": [{ "type": "output_text", "text": "Looking." }],
                    },
                    {
                        "type": "function_call",
                        "id": "fc_1",
                        "call_id": "call_1",
                        "name": "read_file",
                        "arguments": r#"{"path":"a.txt"}"#,
                    },
                    {
                        "type": "function_call_output",
                        "call_id": "call_1",
                        "output": "hello",
                    },
                ],
                "tools": [{
                    "type": "function",
                    "name": "read_file",
                    "description": "Reads a file.",
                    "parameters": { "type": "object" },
                }],
            })),
        }],
        "responses payload"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_maps_incomplete_and_error_events() -> Result<(), Box<dyn Error>> {
    let incomplete = ScriptedTransport::streaming(
        "data: {\"type\":\"response.incomplete\",\"response\":{\"status\":\"incomplete\",\"incomplete_details\":{\"reason\":\"max_output_tokens\"}}}\n\n",
    );
    let events = collect(&incomplete, endpoint(ApiFormat::OpenAiResponses), ask()).await?;
    assert_eq!(events, [done(StopReason::Length, None)], "incomplete");

    let failed = ScriptedTransport::streaming(
        "data: {\"type\":\"response.failed\",\"response\":{\"error\":{\"message\":\"quota exceeded\"}}}\n\n",
    );
    let err = collect(&failed, endpoint(ApiFormat::OpenAiResponses), ask()).await;
    assert_eq!(
        err.map_err(|e| e.to_string()),
        Err("openai responses error: quota exceeded".to_owned()),
        "failed"
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_streams_and_replays_redacted_thinking_while_ignoring_foreign_signatures()
-> Result<(), Box<dyn Error>> {
    let sse = concat!(
        "data: {\"type\":\"content_block_start\",\"index\":0,\"content_block\":{\"type\":\"redacted_thinking\",\"data\":\"red_blob\"}}\n\n",
        "data: {\"type\":\"content_block_stop\",\"index\":0}\n\n",
        "data: {\"type\":\"message_stop\"}\n\n",
    );
    let stream_tx = ScriptedTransport::streaming(sse);
    let events = collect(&stream_tx, endpoint(ApiFormat::Anthropic), ask()).await?;
    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::AnthropicRedacted {
                    data: "red_blob".to_owned(),
                }),
            },
            done(StopReason::Stop, None),
        ],
        "redacted stream"
    );

    let replay_tx = ScriptedTransport::streaming("data: {\"type\":\"message_stop\"}\n\n");
    let req = ModelRequest {
        model: "claude".to_owned(),
        system_prompt: None,
        messages: vec![
            user("Hi"),
            assistant(
                vec![
                    thinking(
                        "",
                        Some(ThinkingReplay::AnthropicRedacted {
                            data: "red_blob".to_owned(),
                        }),
                    ),
                    thinking(
                        "openai summary",
                        Some(ThinkingReplay::OpenAiResponses {
                            id: "rs_1".to_owned(),
                            encrypted_content: Some("enc_1".to_owned()),
                        }),
                    ),
                    text("Answer"),
                ],
                StopReason::Stop,
            ),
            user("Follow up"),
        ],
        ..ask()
    };
    collect(&replay_tx, endpoint(ApiFormat::Anthropic), req).await?;
    let sent = replay_tx.sent();
    assert_eq!(
        sent[0].body.as_ref().ok_or("missing body")?["messages"][1],
        json!({
            "role": "assistant",
            "content": [
                { "type": "redacted_thinking", "data": "red_blob" },
                { "type": "text", "text": "Answer" },
            ],
        }),
        "replayed anthropic blocks without foreign reasoning"
    );
    Ok(())
}

#[tokio::test]
async fn gemini_streams_and_replays_thought_signatures_on_thoughts_and_function_calls()
-> Result<(), Box<dyn Error>> {
    let sse = concat!(
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"plan\",\"thought\":true,\"thoughtSignature\":\"sig_thought\"}]}}]}\n\n",
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"name\":\"bash\",\"args\":{\"command\":\"pwd\"}},\"thoughtSignature\":\"sig_call\"}]},\"finishReason\":\"STOP\"}]}\n\n",
    );
    let stream_tx = ScriptedTransport::streaming(sse);
    let events = collect(&stream_tx, endpoint(ApiFormat::Gemini), ask()).await?;
    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "plan".to_owned(),
            },
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::Gemini {
                    thought_signature: "sig_thought".to_owned(),
                }),
            },
            StreamEvent::ToolCallStart {
                id: "call_0".to_owned(),
                name: "bash".to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: ToolCall {
                    id: "call_0".to_owned(),
                    name: "bash".to_owned(),
                    arguments: json!({ "command": "pwd" }),
                    replay: Some(ToolCallReplay::Gemini {
                        thought_signature: "sig_call".to_owned(),
                    }),
                },
            },
            done(StopReason::ToolUse, None),
        ],
        "gemini signed stream"
    );

    let replay_tx = ScriptedTransport::streaming("");
    let req = ModelRequest {
        model: "gemini-3-pro".to_owned(),
        system_prompt: None,
        messages: vec![
            user("Run pwd"),
            assistant(
                vec![
                    thinking(
                        "plan",
                        Some(ThinkingReplay::Gemini {
                            thought_signature: "sig_thought".to_owned(),
                        }),
                    ),
                    thinking(
                        "claude thought",
                        Some(ThinkingReplay::Anthropic {
                            signature: "anth_sig".to_owned(),
                        }),
                    ),
                    ContentBlock::ToolCall(ToolCall {
                        id: "call_0".to_owned(),
                        name: "bash".to_owned(),
                        arguments: json!({ "command": "pwd" }),
                        replay: Some(ToolCallReplay::Gemini {
                            thought_signature: "sig_call".to_owned(),
                        }),
                    }),
                ],
                StopReason::ToolUse,
            ),
            tool_result("call_0", "bash", "/tmp", false),
        ],
        gemini: GeminiRequest {
            options: GeminiOptions {
                stream: Some(true),
                ..Default::default()
            },
        },
        ..Default::default()
    };
    collect(&replay_tx, endpoint(ApiFormat::Gemini), req).await?;
    let sent = replay_tx.sent();
    assert_eq!(
        sent[0].body.as_ref().ok_or("missing body")?["contents"][1],
        json!({
            "role": "model",
            "parts": [
                {
                    "thought": true,
                    "text": "plan",
                    "thoughtSignature": "sig_thought",
                },
                {
                    "functionCall": {
                        "name": "bash",
                        "args": { "command": "pwd" },
                    },
                    "thoughtSignature": "sig_call",
                },
            ],
        }),
        "gemini replayed signed parts"
    );
    Ok(())
}

#[tokio::test]
async fn openai_chat_serializes_all_mounted_wire_fields_and_streams_builtin_search_citations()
-> Result<(), Box<dyn Error>> {
    let bare_tx = ScriptedTransport::streaming(
        r#"{"choices":[{"message":{"role":"assistant","reasoning_content":"brief thought","content":"Hello!","annotations":[{"type":"url_citation","url_citation":{"url":"https://example.com","title":"Ex"}}]},"finish_reason":"stop"}],"usage":{"prompt_tokens":11,"completion_tokens":5}}"#,
    );
    let bare_req = ModelRequest {
        model: "bare-model".to_owned(),
        system_prompt: Some("System instruction".to_owned()),
        messages: vec![user("Hello")],
        openai_chat: OpenaiChatRequest {
            stream_include_usage: true,
            ..Default::default()
        },
        ..Default::default()
    };
    let bare_events = collect(&bare_tx, endpoint(ApiFormat::OpenAiCompatible), bare_req).await?;
    assert_eq!(
        bare_tx.sent()[0].body,
        Some(json!({
            "model": "bare-model",
            "messages": [
                { "role": "system", "content": "System instruction" },
                { "role": "user", "content": "Hello" },
            ],
        })),
        "unset stream omits stream and stream_options while parsing single JSON response"
    );
    assert_eq!(
        bare_events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "brief thought".to_owned(),
            },
            StreamEvent::ThinkingEnd { replay: None },
            StreamEvent::TextStart,
            delta("Hello!"),
            StreamEvent::TextEnd,
            StreamEvent::WebSearchStart {
                id: "web_search_0".to_owned(),
                query: String::new(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "web_search_0".to_owned(),
                    query: String::new(),
                    sources: vec![WebSearchSource {
                        title: "Ex".to_owned(),
                        url: "https://example.com".to_owned(),
                        snippet: String::new(),
                    }],
                },
            },
            done(
                StopReason::Stop,
                Some(Usage {
                    input: 11,
                    output: 5,
                }),
            ),
        ]
    );

    let sse = concat!(
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"ds_1\",\"type\":\"deepseek_web_search\",\"function\":{\"name\":\"deepseek_web_search\",\"arguments\":\"{}\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"Found it.\",\"annotations\":[{\"type\":\"url_citation\",\"url_citation\":{\"url\":\"https://openai.com/doc\",\"title\":\"OpenAI Doc\"}}]}}]}\n\n",
        "data: {\"choices\":[],\"web_search\":[{\"title\":\"GLM Source\",\"link\":\"https://bigmodel.cn/doc\",\"content\":\"Excerpt\"}]}\n\n",
        "data: [DONE]\n\n",
    );
    let full_tx = ScriptedTransport::streaming(sse);
    let full_req = ModelRequest {
        model: "gpt-5.6".to_owned(),
        session_id: Some("sess-123".to_owned()),
        system_prompt: Some("Dev prompt".to_owned()),
        messages: vec![user("Search")],
        tools: Vec::new(),
        openai_chat: OpenaiChatRequest {
            developer_role: true,
            stream_include_usage: true,
            prompt_cache_key: true,
            options: OpenaiChatOptions {
                reasoning_effort: Some(OpenaiReasoningEffort::High),
                thinking: Some(OpenaiThinkingType::Enabled),
                enable_thinking: Some(true),
                service_tier: Some(OpenaiServiceTier::Priority),
                web_search_options: Some(OpenaiWebSearchOptions {
                    search_context_size: Some(OpenaiSearchContextSize::Medium),
                }),
                deepseek_web_search: true,
                glm_web_search: true,
                max_completion_tokens: Some(8192),
                max_tokens: Some(4096),
                verbosity: Some(OpenaiVerbosity::Low),
                prompt_cache_options: Some(OpenaiPromptCacheOptions {
                    mode: Some(OpenaiPromptCacheMode::Implicit),
                    ttl: Some(OpenaiPromptCacheTtl::M30),
                }),
                prompt_cache_retention: Some(OpenaiPromptCacheRetention::H24),
                temperature: Some(0.7),
                top_p: Some(0.9),
                top_k: Some(40),
                frequency_penalty: Some(0.25),
                presence_penalty: Some(-0.5),
                parallel_tool_calls: Some(false),
                stop: vec!["END".to_owned()],
                stream: Some(true),
                store: Some(false),
                tool_choice: Some(OpenaiToolChoice::RequiredFirstStep),
            },
        },
        ..Default::default()
    };

    let events = collect(&full_tx, endpoint(ApiFormat::OpenAiCompatible), full_req).await?;
    let body = full_tx.sent()[0].body.clone().ok_or("missing body")?;
    assert_eq!(body["messages"][0]["role"], "developer");
    assert_eq!(body["stream_options"], json!({ "include_usage": true }));
    assert_eq!(body["prompt_cache_key"], "sess-123");
    assert_eq!(body["reasoning_effort"], "high");
    assert_eq!(body["thinking"], json!({ "type": "enabled" }));
    assert_eq!(body["enable_thinking"], true);
    assert_eq!(body["service_tier"], "priority");
    assert_eq!(
        body["web_search_options"],
        json!({ "search_context_size": "medium" })
    );
    assert_eq!(
        body["tools"],
        json!([
            { "type": "deepseek_web_search" },
            { "type": "deepseek_read_url" },
            {
                "type": "web_search",
                "web_search": { "enable": true, "search_result": true },
            },
        ])
    );
    assert_eq!(body["max_completion_tokens"], 8192);
    assert_eq!(body["max_tokens"], 4096);
    assert_eq!(body["verbosity"], "low");
    assert_eq!(
        body["prompt_cache_options"],
        json!({ "mode": "implicit", "ttl": "30m" })
    );
    assert_eq!(body["prompt_cache_retention"], "24h");
    assert_eq!(body["temperature"], 0.7);
    assert_eq!(body["top_p"], 0.9);
    assert_eq!(body["top_k"], 40);
    assert_eq!(body["frequency_penalty"], 0.25);
    assert_eq!(body["presence_penalty"], -0.5);
    assert_eq!(body["parallel_tool_calls"], false);
    assert_eq!(body["stop"], json!(["END"]));
    assert_eq!(body["stream"], true);
    assert_eq!(body["store"], false);
    assert_eq!(body["tool_choice"], "required");

    assert_eq!(
        events,
        [
            StreamEvent::TextStart,
            delta("Found it."),
            StreamEvent::TextEnd,
            StreamEvent::WebSearchStart {
                id: "web_search_0".to_owned(),
                query: String::new(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "web_search_0".to_owned(),
                    query: String::new(),
                    sources: vec![
                        WebSearchSource {
                            title: "OpenAI Doc".to_owned(),
                            url: "https://openai.com/doc".to_owned(),
                            snippet: String::new(),
                        },
                        WebSearchSource {
                            title: "GLM Source".to_owned(),
                            url: "https://bigmodel.cn/doc".to_owned(),
                            snippet: "Excerpt".to_owned(),
                        },
                    ],
                },
            },
            done(StopReason::Stop, None),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_serializes_all_mounted_wire_fields_web_search_and_non_streaming_json()
-> Result<(), Box<dyn Error>> {
    let json_tx = ScriptedTransport::streaming(
        r#"{"status":"completed","output":[{"type":"reasoning","id":"rs_9","encrypted_content":"enc_9","summary":[{"text":"step plan"}]},{"type":"web_search_call","id":"ws_9","action":{"query":"rust async","sources":[{"url":"https://rust-lang.org","title":"Rust"}]}},{"type":"message","content":[{"text":"Answer here.","annotations":[{"type":"url_citation","url":"https://doc.rust-lang.org","title":"Rust Docs"}]}]},{"type":"function_call","id":"fc_9","call_id":"call_9","name":"bash","arguments":"{\"cmd\":\"ls\"}"}],"usage":{"input_tokens":42,"output_tokens":19}}"#,
    );
    let non_stream_req = ModelRequest {
        model: "gpt-5.6".to_owned(),
        step: 1,
        messages: vec![user("Check")],
        tools: vec![ToolSpec {
            name: "bash".to_owned(),
            description: "Run shell".to_owned(),
            parameters: json!({ "type": "object" }),
        }],
        openai_responses: OpenaiResponsesRequest {
            options: OpenaiResponsesOptions {
                stream: Some(false),
                tool_choice: Some(OpenaiToolChoice::RequiredFirstStep),
                ..Default::default()
            },
            ..Default::default()
        },
        ..Default::default()
    };
    let json_events = collect(
        &json_tx,
        endpoint(ApiFormat::OpenAiResponses),
        non_stream_req,
    )
    .await?;
    let json_body = json_tx.sent()[0].body.clone().ok_or("missing body")?;
    assert_eq!(json_body["stream"], false);
    assert_eq!(json_body.get("store"), None, "unset store omitted");
    assert_eq!(json_body.get("include"), None, "unmounted include omitted");
    assert_eq!(
        json_body.get("tool_choice"),
        None,
        "RequiredFirstStep omitted on step 1"
    );
    assert_eq!(
        json_events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "step plan".to_owned(),
            },
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::OpenAiResponses {
                    id: "rs_9".to_owned(),
                    encrypted_content: Some("enc_9".to_owned()),
                }),
            },
            StreamEvent::WebSearchStart {
                id: "ws_9".to_owned(),
                query: "rust async".to_owned(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "ws_9".to_owned(),
                    query: "rust async".to_owned(),
                    sources: vec![WebSearchSource {
                        title: "Rust".to_owned(),
                        url: "https://rust-lang.org".to_owned(),
                        snippet: String::new(),
                    }],
                },
            },
            StreamEvent::TextStart,
            delta("Answer here."),
            StreamEvent::TextEnd,
            StreamEvent::ToolCallStart {
                id: "call_9".to_owned(),
                name: "bash".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"cmd":"ls"}"#.to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: ToolCall {
                    id: "call_9".to_owned(),
                    name: "bash".to_owned(),
                    arguments: json!({ "cmd": "ls" }),
                    replay: Some(ToolCallReplay::OpenAiResponses {
                        item_id: "fc_9".to_owned(),
                    }),
                },
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 42,
                    output: 19,
                }),
            ),
        ]
    );

    let sse = concat!(
        "data: {\"type\":\"response.output_item.added\",\"output_index\":0,\"item\":{\"type\":\"web_search_call\",\"id\":\"ws_1\",\"action\":{\"query\":\"openai responses\"}}}\n\n",
        "data: {\"type\":\"response.output_item.done\",\"output_index\":0,\"item\":{\"type\":\"web_search_call\",\"id\":\"ws_1\",\"action\":{\"query\":\"openai responses\",\"sources\":[{\"url\":\"https://openai.com/responses\",\"title\":\"Responses API\"}]}}}\n\n",
        "data: {\"type\":\"response.output_text.delta\",\"delta\":\"See docs.\"}\n\n",
        "data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\",\"usage\":{\"input_tokens\":10,\"output_tokens\":4}}}\n\n",
    );
    let stream_tx = ScriptedTransport::streaming(sse);
    let full_req = ModelRequest {
        model: "gpt-5.6-sol".to_owned(),
        session_id: Some("sess-resp-1".to_owned()),
        step: 0,
        system_prompt: Some("Follow instructions.".to_owned()),
        messages: vec![user("Search")],
        tools: Vec::new(),
        openai_responses: OpenaiResponsesRequest {
            encrypted_reasoning: true,
            prompt_cache_key: true,
            options: OpenaiResponsesOptions {
                stream: Some(true),
                store: Some(false),
                reasoning_effort: Some(OpenaiReasoningEffort::Xhigh),
                reasoning_summary: Some(OpenaiReasoningSummary::Auto),
                reasoning_context: Some(OpenaiReasoningContext::AllTurns),
                reasoning_mode: Some(OpenaiReasoningMode::Pro),
                service_tier: Some(OpenaiResponsesServiceTier::Ultrafast),
                web_search: Some(OpenaiWebSearchOptions {
                    search_context_size: Some(OpenaiSearchContextSize::High),
                }),
                tool_choice: Some(OpenaiToolChoice::RequiredFirstStep),
                max_output_tokens: Some(32_768),
                max_tool_calls: Some(5),
                text_verbosity: Some(OpenaiVerbosity::Medium),
                prompt_cache_options: Some(OpenaiResponsesPromptCacheOptions {
                    mode: Some(OpenaiPromptCacheMode::Explicit),
                    ttl: Some(OpenaiResponsesPromptCacheTtl::H12),
                }),
                prompt_cache_retention: Some(OpenaiPromptCacheRetention::H24),
                temperature: Some(0.5),
                top_p: Some(0.95),
                parallel_tool_calls: Some(true),
            },
        },
        ..Default::default()
    };
    let stream_events = collect(&stream_tx, endpoint(ApiFormat::OpenAiResponses), full_req).await?;
    let body = stream_tx.sent()[0].body.clone().ok_or("missing body")?;
    assert_eq!(body["instructions"], "Follow instructions.");
    assert_eq!(body["stream"], true);
    assert_eq!(body["store"], false);
    assert_eq!(body["prompt_cache_key"], "sess-resp-1");
    assert_eq!(
        body["include"],
        json!([
            "reasoning.encrypted_content",
            "web_search_call.action.sources",
        ])
    );
    assert_eq!(
        body["reasoning"],
        json!({
            "effort": "xhigh",
            "summary": "auto",
            "context": "all_turns",
            "mode": "pro",
        })
    );
    assert_eq!(body["service_tier"], "ultrafast");
    assert_eq!(
        body["tools"],
        json!([{ "type": "web_search", "search_context_size": "high" }])
    );
    assert_eq!(body["tool_choice"], "required");
    assert_eq!(body["max_output_tokens"], 32_768);
    assert_eq!(body["max_tool_calls"], 5);
    assert_eq!(body["text"], json!({ "verbosity": "medium" }));
    assert_eq!(
        body["prompt_cache_options"],
        json!({ "mode": "explicit", "ttl": "12h" })
    );
    assert_eq!(body["prompt_cache_retention"], "24h");
    assert_eq!(body["temperature"], 0.5);
    assert_eq!(body["top_p"], 0.95);
    assert_eq!(body["parallel_tool_calls"], true);
    assert_eq!(
        stream_events,
        [
            StreamEvent::WebSearchStart {
                id: "ws_1".to_owned(),
                query: "openai responses".to_owned(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "ws_1".to_owned(),
                    query: "openai responses".to_owned(),
                    sources: vec![WebSearchSource {
                        title: "Responses API".to_owned(),
                        url: "https://openai.com/responses".to_owned(),
                        snippet: String::new(),
                    }],
                },
            },
            StreamEvent::TextStart,
            delta("See docs."),
            StreamEvent::TextEnd,
            done(
                StopReason::Stop,
                Some(Usage {
                    input: 10,
                    output: 4,
                }),
            ),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_serializes_wire_features_web_search_and_non_streaming_json()
-> Result<(), Box<dyn Error>> {
    let json_payload = json!({
        "id": "msg_01",
        "type": "message",
        "role": "assistant",
        "content": [
            { "type": "thinking", "thinking": "check rust", "signature": "sig_1" },
            { "type": "redacted_thinking", "data": "enc_1" },
            {
                "type": "server_tool_use",
                "id": "srvtoolu_1",
                "name": "deepseek_web_search",
                "input": { "action": "search", "queries": ["rust 2026", "cargo"] }
            },
            {
                "type": "web_search_tool_result",
                "tool_use_id": "srvtoolu_1",
                "content": [
                    {
                        "type": "web_search_result",
                        "title": "Rust Lang",
                        "url": "https://www.rust-lang.org",
                        "page_age": "1d"
                    }
                ]
            },
            { "type": "text", "text": "Here you go." },
            {
                "type": "tool_use",
                "id": "toolu_1",
                "name": "read_file",
                "input": { "path": "Cargo.toml" }
            }
        ],
        "stop_reason": "tool_use",
        "usage": { "input_tokens": 42, "output_tokens": 17 }
    })
    .to_string();
    let json_tx = ScriptedTransport::streaming(&json_payload);
    let non_stream_req = ModelRequest {
        model: "deepseek-v4-pro".to_owned(),
        step: 1,
        messages: vec![user("Check Cargo.toml")],
        tools: vec![ToolSpec {
            name: "read_file".to_owned(),
            description: "Read file".to_owned(),
            parameters: json!({ "type": "object" }),
        }],
        anthropic: AnthropicRequest {
            options: AnthropicOptions {
                deepseek_web_search: true,
                tool_choice: Some(AnthropicToolChoice::AnyFirstStep),
                disable_parallel_tool_use: Some(true),
                thinking_display: Some(AnthropicThinkingDisplay::Summarized),
                ..Default::default()
            },
        },
        ..Default::default()
    };
    let json_events = collect(&json_tx, endpoint(ApiFormat::Anthropic), non_stream_req).await?;
    let json_sent = &json_tx.sent()[0];
    let json_body = json_sent.body.as_ref().ok_or("missing body")?;
    assert!(json_body.get("stream").is_none());
    assert!(json_body.get("max_tokens").is_none());
    assert_eq!(
        json_body["thinking"],
        json!({ "type": "adaptive", "display": "summarized" })
    );
    assert_eq!(
        json_body["tool_choice"],
        json!({ "type": "auto", "disable_parallel_tool_use": true })
    );
    assert_eq!(
        json_body["tools"],
        json!([
            {
                "name": "read_file",
                "description": "Read file",
                "input_schema": { "type": "object" },
            },
            { "type": "deepseek_web_search", "name": "deepseek_web_search" },
            { "type": "deepseek_read_url", "name": "deepseek_read_url" },
        ])
    );
    assert_eq!(
        json_events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "check rust".to_owned(),
            },
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::Anthropic {
                    signature: "sig_1".to_owned(),
                }),
            },
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::AnthropicRedacted {
                    data: "enc_1".to_owned(),
                }),
            },
            StreamEvent::WebSearchStart {
                id: "srvtoolu_1".to_owned(),
                query: "rust 2026, cargo".to_owned(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "srvtoolu_1".to_owned(),
                    query: "rust 2026, cargo".to_owned(),
                    sources: vec![WebSearchSource {
                        title: "Rust Lang".to_owned(),
                        url: "https://www.rust-lang.org".to_owned(),
                        snippet: "1d".to_owned(),
                    }],
                },
            },
            StreamEvent::TextStart,
            delta("Here you go."),
            StreamEvent::TextEnd,
            StreamEvent::ToolCallStart {
                id: "toolu_1".to_owned(),
                name: "read_file".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"path":"Cargo.toml"}"#.to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: call("toolu_1", "read_file", json!({ "path": "Cargo.toml" })),
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 42,
                    output: 17,
                }),
            ),
        ]
    );

    let sse = concat!(
        "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":15}}}\n\n",
        "data: {\"type\":\"content_block_start\",\"content_block\":{\"type\":\"server_tool_use\",\"id\":\"srvtoolu_2\",\"name\":\"web_search\"}}\n\n",
        "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"input_json_delta\",\"partial_json\":\"{\\\"query\\\":\\\"claude 5.5\\\"}\"}}\n\n",
        "data: {\"type\":\"content_block_stop\"}\n\n",
        "data: {\"type\":\"content_block_start\",\"content_block\":{\"type\":\"web_search_tool_result\",\"tool_use_id\":\"srvtoolu_2\",\"content\":[{\"type\":\"web_search_result\",\"title\":\"Claude Docs\",\"url\":\"https://platform.claude.com\"}]}}\n\n",
        "data: {\"type\":\"content_block_stop\"}\n\n",
        "data: {\"type\":\"content_block_start\",\"content_block\":{\"type\":\"text\"}}\n\n",
        "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"Found it.\"}}\n\n",
        "data: {\"type\":\"content_block_stop\"}\n\n",
        "data: {\"type\":\"message_delta\",\"delta\":{\"stop_reason\":\"end_turn\"},\"usage\":{\"output_tokens\":9}}\n\n",
        "data: {\"type\":\"message_stop\"}\n\n",
    );
    let stream_tx = ScriptedTransport::streaming(sse);
    let full_req = ModelRequest {
        model: "claude-opus-5-5".to_owned(),
        step: 0,
        system_prompt: Some("Be thorough.".to_owned()),
        messages: vec![user("Search Claude 5.5")],
        anthropic: AnthropicRequest {
            options: AnthropicOptions {
                stream: Some(true),
                max_tokens: Some(128_000),
                effort: Some(AnthropicEffort::Xhigh),
                thinking: Some(AnthropicThinkingType::Enabled),
                thinking_display: Some(AnthropicThinkingDisplay::Summarized),
                thinking_budget_tokens: Some(16_384),
                web_search: Some(AnthropicWebSearchOptions { max_uses: Some(5) }),
                cache_control: Some(AnthropicCacheControl {
                    ttl: Some(AnthropicCacheTtl::H1),
                }),
                tool_choice: Some(AnthropicToolChoice::AnyFirstStep),
                disable_parallel_tool_use: Some(false),
                service_tier: Some(AnthropicServiceTier::StandardOnly),
                speed: Some(AnthropicSpeed::Fast),
                stop_sequences: vec!["</done>".to_owned()],
                temperature: Some(0.4),
                top_p: Some(0.95),
                top_k: Some(40),
                ..Default::default()
            },
        },
        ..Default::default()
    };
    let stream_events = collect(&stream_tx, endpoint(ApiFormat::Anthropic), full_req).await?;
    let sent = &stream_tx.sent()[0];
    assert_eq!(
        sent.headers,
        vec![
            header("anthropic-version", "2023-06-01"),
            header("x-api-key", "key"),
            header("anthropic-beta", "fast-mode-2026-02-01"),
        ]
    );
    let body = sent.body.as_ref().ok_or("missing body")?;
    assert_eq!(body["system"], "Be thorough.");
    assert_eq!(body["stream"], true);
    assert_eq!(body["max_tokens"], 128_000);
    assert_eq!(body["output_config"], json!({ "effort": "xhigh" }));
    assert_eq!(
        body["thinking"],
        json!({
            "type": "enabled",
            "budget_tokens": 16_384,
            "display": "summarized",
        })
    );
    assert_eq!(
        body["tools"],
        json!([{
            "type": "web_search_20250305",
            "name": "web_search",
            "max_uses": 5,
        }])
    );
    assert_eq!(
        body["tool_choice"],
        json!({ "type": "any", "disable_parallel_tool_use": false })
    );
    assert_eq!(
        body["cache_control"],
        json!({ "type": "ephemeral", "ttl": "1h" })
    );
    assert_eq!(body["service_tier"], "standard_only");
    assert_eq!(body["speed"], "fast");
    assert_eq!(body["stop_sequences"], json!(["</done>"]));
    assert_eq!(body["temperature"], 0.4);
    assert_eq!(body["top_p"], 0.95);
    assert_eq!(body["top_k"], 40);
    assert_eq!(
        stream_events,
        [
            StreamEvent::WebSearchStart {
                id: "srvtoolu_2".to_owned(),
                query: String::new(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "srvtoolu_2".to_owned(),
                    query: "claude 5.5".to_owned(),
                    sources: vec![WebSearchSource {
                        title: "Claude Docs".to_owned(),
                        url: "https://platform.claude.com".to_owned(),
                        snippet: String::new(),
                    }],
                },
            },
            StreamEvent::TextStart,
            delta("Found it."),
            StreamEvent::TextEnd,
            done(
                StopReason::Stop,
                Some(Usage {
                    input: 15,
                    output: 9,
                }),
            ),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn gemini_encodes_wire_options_grounding_and_non_streaming_json() -> Result<(), Box<dyn Error>>
{
    let sse = concat!(
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"toolCall\":{\"args\":{\"queries\":[\"gemini 4 neon\"]}}},{\"text\":\"thinking...\",\"thought\":true,\"thoughtSignature\":\"sig_g4\"}]},\"groundingMetadata\":{\"webSearchQueries\":[\"gemini 4 neon\"],\"groundingChunks\":[{\"web\":{\"uri\":\"https://aistudio.google.com/docs/models\",\"title\":\"Gemini Models\"}}]},\"urlContextMetadata\":{\"urlMetadata\":[{\"retrievedUrl\":\"https://aistudio.google.com/docs/thinking\"}]}}]}\n\n",
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"Gemini 4 is live.\"}]},\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":22,\"candidatesTokenCount\":11}}\n\n",
    );
    let stream_tx = ScriptedTransport::streaming(sse);
    let req = ModelRequest {
        model: "gemini-4-neon".to_owned(),
        step: 0,
        system_prompt: Some("Cite sources.".to_owned()),
        messages: vec![user("Search Gemini 4")],
        tools: vec![ToolSpec {
            name: "read_file".to_owned(),
            description: "Reads a file.".to_owned(),
            parameters: json!({ "type": "object" }),
        }],
        gemini: GeminiRequest {
            options: GeminiOptions {
                stream: Some(true),
                store: Some(false),
                thinking_level: Some(GeminiThinkingLevel::Xhigh),
                include_thoughts: Some(true),
                service_tier: Some(GeminiServiceTier::Flex),
                max_output_tokens: Some(65_536),
                function_calling_mode: Some(GeminiFunctionCallingMode::AnyFirstStep),
                google_search: true,
                url_context: true,
                temperature: Some(0.2),
                top_p: Some(0.9),
                top_k: Some(32),
                stop_sequences: vec!["END".to_owned()],
                presence_penalty: Some(0.1),
                frequency_penalty: Some(-0.1),
                seed: Some(7),
                media_resolution: Some(GeminiMediaResolution::High),
                ..Default::default()
            },
        },
        ..Default::default()
    };
    let events = collect(&stream_tx, endpoint(ApiFormat::Gemini), req).await?;
    let sent = &stream_tx.sent()[0];
    assert_eq!(
        sent.url,
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-4-neon:streamGenerateContent?alt=sse"
    );
    let body = sent.body.as_ref().ok_or("missing body")?;
    assert_eq!(body["serviceTier"], "flex");
    assert_eq!(body["store"], false);
    assert_eq!(
        body["tools"],
        json!([
            { "googleSearch": {} },
            { "urlContext": {} },
            {
                "functionDeclarations": [{
                    "name": "read_file",
                    "description": "Reads a file.",
                    "parameters": { "type": "object" },
                }],
            },
        ])
    );
    assert_eq!(
        body["toolConfig"],
        json!({
            "includeServerSideToolInvocations": true,
            "functionCallingConfig": { "mode": "ANY" },
        })
    );
    assert_eq!(
        body["generationConfig"],
        json!({
            "maxOutputTokens": 65_536,
            "temperature": 0.2,
            "topP": 0.9,
            "topK": 32,
            "stopSequences": ["END"],
            "presencePenalty": 0.1,
            "frequencyPenalty": -0.1,
            "seed": 7,
            "mediaResolution": "MEDIA_RESOLUTION_HIGH",
            "thinkingConfig": {
                "thinkingLevel": "XHIGH",
                "includeThoughts": true,
            },
        })
    );
    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "thinking...".to_owned(),
            },
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::Gemini {
                    thought_signature: "sig_g4".to_owned(),
                }),
            },
            StreamEvent::TextStart,
            delta("Gemini 4 is live."),
            StreamEvent::TextEnd,
            StreamEvent::WebSearchStart {
                id: "grounding_0".to_owned(),
                query: "gemini 4 neon".to_owned(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "grounding_0".to_owned(),
                    query: "gemini 4 neon".to_owned(),
                    sources: vec![
                        WebSearchSource {
                            title: "Gemini Models".to_owned(),
                            url: "https://aistudio.google.com/docs/models".to_owned(),
                            snippet: String::new(),
                        },
                        WebSearchSource {
                            title: "https://aistudio.google.com/docs/thinking".to_owned(),
                            url: "https://aistudio.google.com/docs/thinking".to_owned(),
                            snippet: String::new(),
                        },
                    ],
                },
            },
            done(
                StopReason::Stop,
                Some(Usage {
                    input: 22,
                    output: 11,
                }),
            ),
        ]
    );

    let single_json = r#"{"candidates":[{"content":{"parts":[{"text":"plan","thought":true,"thoughtSignature":"sig_ns"},{"functionCall":{"id":"fc_99","name":"read_file","args":{"path":"README.md"}},"thoughtSignature":"sig_fc"}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":10,"candidatesTokenCount":5}}"#;
    let json_tx = ScriptedTransport::streaming(single_json);
    let non_stream_req = ModelRequest {
        model: "gemini-4-carbon".to_owned(),
        step: 1,
        messages: vec![user("Read README")],
        tools: vec![ToolSpec {
            name: "read_file".to_owned(),
            description: "Reads a file.".to_owned(),
            parameters: json!({ "type": "object" }),
        }],
        gemini: GeminiRequest {
            options: GeminiOptions {
                stream: Some(false),
                function_calling_mode: Some(GeminiFunctionCallingMode::AnyFirstStep),
                ..Default::default()
            },
        },
        ..Default::default()
    };
    let json_events = collect(&json_tx, endpoint(ApiFormat::Gemini), non_stream_req).await?;
    let json_sent = &json_tx.sent()[0];
    assert_eq!(
        json_sent.url,
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-4-carbon:generateContent"
    );
    assert!(
        json_sent
            .body
            .as_ref()
            .ok_or("missing body")?
            .get("toolConfig")
            .is_none(),
        "AnyFirstStep omitted on step 1"
    );
    assert_eq!(
        json_events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta {
                delta: "plan".to_owned(),
            },
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::Gemini {
                    thought_signature: "sig_ns".to_owned(),
                }),
            },
            StreamEvent::ToolCallStart {
                id: "fc_99".to_owned(),
                name: "read_file".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"path":"README.md"}"#.to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: ToolCall {
                    id: "fc_99".to_owned(),
                    name: "read_file".to_owned(),
                    arguments: json!({ "path": "README.md" }),
                    replay: Some(ToolCallReplay::Gemini {
                        thought_signature: "sig_fc".to_owned(),
                    }),
                },
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 10,
                    output: 5,
                }),
            ),
        ]
    );
    Ok(())
}
