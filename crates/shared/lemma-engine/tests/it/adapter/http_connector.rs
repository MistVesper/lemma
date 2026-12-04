//! Requests, streams, and model lists of each API format through `HttpConnector`.

use futures::StreamExt;
use lemma_engine::adapter::HttpConnector;
use lemma_engine::model::{Adapter, ApiFormat, Connector, Endpoint, ModelRequest};
use lemma_engine::model::{
    ContentBlock, Message, StopReason, StreamEvent, TextContent, ThinkingContent, ToolCall, ToolSpec,
};
use serde_json::{Value, json};

use super::scripted_transport::{Reply, ScriptedTransport, Sent};

const OPENAI: ApiFormat = ApiFormat::OpenAiCompatible;
const ANTHROPIC: ApiFormat = ApiFormat::Anthropic;
const GEMINI: ApiFormat = ApiFormat::Gemini;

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
    ContentBlock::Text(TextContent { text: text.to_owned() })
}

fn thinking(thinking: &str, signature: Option<&str>) -> ContentBlock {
    let signature = signature.map(str::to_owned);
    ContentBlock::Thinking(ThinkingContent {
        thinking: thinking.to_owned(),
        signature,
        started_at: None,
        finished_at: None,
    })
}

fn call(id: &str, name: &str, arguments: Value) -> ContentBlock {
    ContentBlock::ToolCall(ToolCall {
        id: id.to_owned(),
        name: name.to_owned(),
        arguments,
        started_at: None,
        finished_at: None,
    })
}

fn tool_result(id: &str, name: &str, output: &str, is_error: bool) -> Message {
    Message::ToolResult {
        tool_call_id: id.to_owned(),
        tool_name: name.to_owned(),
        content: vec![text(output)],
        is_error,
    }
}

fn assistant(content: Vec<ContentBlock>) -> Message {
    Message::Assistant { content, stop_reason: StopReason::ToolUse, usage: None }
}

fn user(message: &str) -> Message {
    Message::User { content: vec![text(message)] }
}

fn history() -> ModelRequest {
    ModelRequest {
        model: "m".to_owned(),
        system_prompt: Some("Be brief.".to_owned()),
        messages: vec![
            user("Hi"),
            assistant(vec![
                thinking("plan", Some("sig")),
                text("Let me look."),
                call("call-1", "read_file", json!({ "path": "a.txt" })),
            ]),
            tool_result("call-1", "read_file", r#"{"lines":2}"#, false),
            assistant(vec![thinking("retry", None), call("call-2", "bash", json!({ "command": "ls" }))]),
            tool_result("call-2", "bash", "denied", true),
            assistant(vec![text("Done.")]),
            user("Thanks"),
        ],
        tools: vec![ToolSpec {
            name: "read_file".to_owned(),
            description: "Reads a file.".to_owned(),
            parameters: json!({ "type": "object" }),
        }],
    }
}

fn ask() -> ModelRequest {
    ModelRequest { model: "m".to_owned(), system_prompt: None, messages: vec![user("Hi")], tools: Vec::new() }
}

fn label(event: &StreamEvent) -> String {
    match event {
        StreamEvent::TextStart => "text_start".to_owned(),
        StreamEvent::TextDelta { delta } => format!("text {delta}"),
        StreamEvent::TextEnd => "text_end".to_owned(),
        StreamEvent::ThinkingStart => "thinking_start".to_owned(),
        StreamEvent::ThinkingDelta { delta } => format!("thinking {delta}"),
        StreamEvent::ThinkingEnd { signature: None } => "thinking_end".to_owned(),
        StreamEvent::ThinkingEnd { signature: Some(signature) } => format!("thinking_end {signature}"),
        StreamEvent::ToolCallStart { id, name } => format!("tool_start {id} {name}"),
        StreamEvent::ToolCallDelta { delta } => format!("tool_delta {delta}"),
        StreamEvent::ToolCallEnd { call } => format!("tool_end {} {} {}", call.id, call.name, call.arguments),
        StreamEvent::Done { stop_reason, usage: None } => format!("done {stop_reason:?}"),
        StreamEvent::Done { stop_reason, usage: Some(u) } => format!("done {stop_reason:?} {}/{}", u.input, u.output),
    }
}

async fn stream(transport: &ScriptedTransport, endpoint: Endpoint, request: ModelRequest) -> Vec<String> {
    let adapter = HttpConnector::new(transport.clone()).connect(endpoint);
    match adapter.stream(request).await {
        Err(error) => vec![format!("refused {error}")],
        Ok(events) => {
            events
                .map(|event| event.map_or_else(|error| format!("error {error}"), |event| label(&event)))
                .collect()
                .await
        }
    }
}

#[tokio::test]
async fn requests_carry_history_tools_and_credentials_in_each_format() {
    let cases = [
        (
            OPENAI,
            "data: [DONE]\n\n",
            "https://api.openai.com/v1/chat/completions",
            vec![header("authorization", "Bearer key")],
            json!({
                "model": "m",
                "messages": [
                    { "role": "system", "content": "Be brief." },
                    { "role": "user", "content": "Hi" },
                    { "role": "assistant", "content": "Let me look.", "tool_calls": [{ "id": "call-1", "type": "function",
                        "function": { "name": "read_file", "arguments": r#"{"path":"a.txt"}"# } }] },
                    { "role": "tool", "tool_call_id": "call-1", "content": r#"{"lines":2}"# },
                    { "role": "assistant", "content": "", "tool_calls": [{ "id": "call-2", "type": "function",
                        "function": { "name": "bash", "arguments": r#"{"command":"ls"}"# } }] },
                    { "role": "tool", "tool_call_id": "call-2", "content": "denied" },
                    { "role": "assistant", "content": "Done." },
                    { "role": "user", "content": "Thanks" },
                ],
                "stream": true,
                "stream_options": { "include_usage": true },
                "tools": [{ "type": "function", "function": {
                    "name": "read_file", "description": "Reads a file.", "parameters": { "type": "object" },
                } }],
            }),
        ),
        (
            ANTHROPIC,
            "data: {\"type\":\"message_stop\"}\n\n",
            "https://api.anthropic.com/v1/messages",
            vec![header("anthropic-version", "2023-06-01"), header("x-api-key", "key")],
            json!({
                "model": "m",
                "max_tokens": 8192,
                "system": "Be brief.",
                "messages": [
                    { "role": "user", "content": "Hi" },
                    { "role": "assistant", "content": [
                        { "type": "thinking", "thinking": "plan", "signature": "sig" },
                        { "type": "text", "text": "Let me look." },
                        { "type": "tool_use", "id": "call-1", "name": "read_file", "input": { "path": "a.txt" } },
                    ] },
                    { "role": "user", "content": [{ "type": "tool_result",
                        "tool_use_id": "call-1", "content": r#"{"lines":2}"#, "is_error": false }] },
                    { "role": "assistant", "content": [
                        { "type": "tool_use", "id": "call-2", "name": "bash", "input": { "command": "ls" } },
                    ] },
                    { "role": "user", "content": [{ "type": "tool_result",
                        "tool_use_id": "call-2", "content": "denied", "is_error": true }] },
                    { "role": "assistant", "content": "Done." },
                    { "role": "user", "content": "Thanks" },
                ],
                "stream": true,
                "tools": [{ "name": "read_file", "description": "Reads a file.", "input_schema": { "type": "object" } }],
            }),
        ),
        (
            GEMINI,
            "",
            "https://generativelanguage.googleapis.com/v1beta/models/m:streamGenerateContent?alt=sse",
            vec![header("x-goog-api-key", "key")],
            json!({
                "systemInstruction": { "parts": [{ "text": "Be brief." }] },
                "contents": [
                    { "role": "user", "parts": [{ "text": "Hi" }] },
                    { "role": "model", "parts": [
                        { "text": "Let me look." },
                        { "functionCall": { "name": "read_file", "args": { "path": "a.txt" } } },
                    ] },
                    { "role": "user", "parts": [{ "functionResponse": { "name": "read_file", "response": { "lines": 2 } } }] },
                    { "role": "model", "parts": [{ "functionCall": { "name": "bash", "args": { "command": "ls" } } }] },
                    { "role": "user", "parts": [{ "functionResponse": { "name": "bash", "response": { "text": "denied" } } }] },
                    { "role": "model", "parts": [{ "text": "Done." }] },
                    { "role": "user", "parts": [{ "text": "Thanks" }] },
                ],
                "tools": [{ "functionDeclarations": [{
                    "name": "read_file", "description": "Reads a file.", "parameters": { "type": "object" },
                }] }],
            }),
        ),
    ];
    for (format, terminal, url, headers, body) in cases {
        let transport = ScriptedTransport::new([Reply::body(terminal)]);

        let events = stream(&transport, endpoint(format), history()).await;

        let expected = Sent { url: url.to_owned(), headers, body: Some(body) };
        assert_eq!(transport.sent(), [expected], "{format:?} request");
        assert_eq!(events, ["done Stop"], "{format:?} events");
    }
}

#[tokio::test]
async fn base_url_and_api_path_override_the_format_defaults() {
    let cases = [
        (OPENAI, "/v2/chat", "https://proxy.example/api/v2/chat", vec![]),
        (ANTHROPIC, "/messages", "https://proxy.example/api/messages", vec![header("anthropic-version", "2023-06-01")]),
        (GEMINI, "/models/{model}:stream", "https://proxy.example/api/models/m:stream", vec![]),
    ];
    for (format, api_path, url, headers) in cases {
        let transport = ScriptedTransport::new([Reply::body("")]);
        let endpoint = Endpoint {
            base_url: "https://proxy.example/api/".to_owned(),
            api_path: api_path.to_owned(),
            api_key: String::new(),
            ..endpoint(format)
        };

        stream(&transport, endpoint, ask()).await;

        let sent = transport.sent();
        assert_eq!((sent[0].url.as_str(), &sent[0].headers), (url, &headers), "{format:?} target");
        assert_eq!(sent[0].body.as_ref().map(|body| body.get("tools")), Some(None), "{format:?} sends no tools");
    }
}

#[tokio::test]
async fn streams_normalize_into_canonical_events() {
    let tool_call = r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"bash","arguments":"{\"command\":\"ls\"}"}}]}}]}"#;
    let cases: Vec<(&str, ApiFormat, Reply, &[&str])> = vec![
        (
            "openai: keep-alive and CRLF lines, an unterminated last line, and EOF closing every block",
            OPENAI,
            Reply::body(concat!(
                ": keep-alive\r\n",
                "data: {\"choices\":[{\"delta\":{\"reasoning\":\"hmm\"}}]}\r\n\r\n",
                "data: {\"choices\":[{\"delta\":{\"content\":\"Let me\"}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",",
                "\"function\":{\"name\":\"bash\",\"arguments\":\"{\\\"command\\\":\"}}]}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0}]}}]}\n\n",
                "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,",
                "\"function\":{\"arguments\":\"\\\"ls\\\"}\"}}]}}]}\n\n",
                "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":4}}",
            )),
            &[
                "thinking_start",
                "thinking hmm",
                "thinking_end",
                "text_start",
                "text Let me",
                "text_end",
                "tool_start c1 bash",
                r#"tool_delta {"command":"#,
                r#"tool_delta "ls"}"#,
                r#"tool_end c1 bash {"command":"ls"}"#,
                "done ToolUse 3/4",
            ],
        ),
        (
            "openai: text with usage after the finish reason",
            OPENAI,
            Reply::sse(&[
                r#"{"choices":[{"delta":{"content":"你好"},"finish_reason":null}]}"#,
                r#"{"choices":[{"delta":{"content":"世界"},"finish_reason":null}]}"#,
                r#"{"choices":[{"delta":{},"finish_reason":"stop"}]}"#,
                r#"{"choices":[],"usage":{"prompt_tokens":10,"completion_tokens":4}}"#,
                "[DONE]",
            ]),
            &["text_start", "text 你好", "text 世界", "text_end", "done Stop 10/4"],
        ),
        (
            "openai: reasoning in both fields, then text and a tool call split across chunks",
            OPENAI,
            Reply::sse(&[
                r#"{"choices":[{"delta":{"reasoning_content":"让我"}}]}"#,
                r#"{"choices":[{"delta":{"reasoning":"想想"}}]}"#,
                r#"{"choices":[{"delta":{"content":"答案"}}]}"#,
                r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_1","function":{"name":"get_weather","arguments":""}}]}}]}"#,
                r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"{\"city\":"}}]}}]}"#,
                r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"arguments":"\"北京\"}"}}]}}]}"#,
                r#"{"choices":[{"delta":{},"finish_reason":"tool_calls"}]}"#,
                "[DONE]",
            ]),
            &[
                "thinking_start",
                "thinking 让我",
                "thinking 想想",
                "thinking_end",
                "text_start",
                "text 答案",
                "text_end",
                "tool_start call_1 get_weather",
                r#"tool_delta {"city":"#,
                r#"tool_delta "北京"}"#,
                r#"tool_end call_1 get_weather {"city":"北京"}"#,
                "done ToolUse",
            ],
        ),
        (
            "openai: a stop finish reason after a tool call is tool use",
            OPENAI,
            Reply::sse(&[
                r#"{"choices":[{"delta":{"content":"Run."}}]}"#,
                tool_call,
                r#"{"choices":[{"delta":{},"finish_reason":"stop"}]}"#,
                "[DONE]",
            ]),
            &[
                "text_start",
                "text Run.",
                "text_end",
                "tool_start c1 bash",
                r#"tool_delta {"command":"ls"}"#,
                r#"tool_end c1 bash {"command":"ls"}"#,
                "done ToolUse",
            ],
        ),
        (
            "openai: a tool call is tool use at EOF too",
            OPENAI,
            Reply::sse(&[tool_call, r#"{"choices":[{"delta":{},"finish_reason":"stop"}]}"#]),
            &[
                "tool_start c1 bash",
                r#"tool_delta {"command":"ls"}"#,
                r#"tool_end c1 bash {"command":"ls"}"#,
                "done ToolUse",
            ],
        ),
        (
            "openai: a finish reason in the chunk that carries usage",
            OPENAI,
            Reply::sse(&[
                tool_call,
                r#"{"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":3,"completion_tokens":4}}"#,
                "[DONE]",
            ]),
            &[
                "tool_start c1 bash",
                r#"tool_delta {"command":"ls"}"#,
                r#"tool_end c1 bash {"command":"ls"}"#,
                "done ToolUse 3/4",
            ],
        ),
        (
            "openai: arguments cut off by the length limit stay raw",
            OPENAI,
            Reply::sse(&[
                r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name":"bash","arguments":"{\"comm"}}]}}]}"#,
                r#"{"choices":[{"finish_reason":"length"}]}"#,
                "[DONE]",
            ]),
            &["tool_start c1 bash", r#"tool_delta {"comm"#, r#"tool_end c1 bash "{\"comm""#, "done Length"],
        ),
        (
            "openai: argument fragments before the call name are kept but not previewed",
            OPENAI,
            Reply::sse(&[
                r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"arguments":"{\"command\":"}}]}}]}"#,
                r#"{"choices":[{"delta":{"tool_calls":[{"index":0,"function":{"name":"bash","arguments":"\"ls\"}"}}]}}]}"#,
                r#"{"choices":[{"finish_reason":"tool_calls"}]}"#,
                "[DONE]",
            ]),
            &["tool_start c1 bash", r#"tool_delta "ls"}"#, r#"tool_end c1 bash {"command":"ls"}"#, "done ToolUse"],
        ),
        (
            "openai: text closes before reasoning that follows it",
            OPENAI,
            Reply::sse(&[
                r#"{"choices":[{"delta":{"content":"A"}}]}"#,
                r#"{"choices":[{"delta":{"reasoning_content":"B"}}]}"#,
            ]),
            &["text_start", "text A", "text_end", "thinking_start", "thinking B", "thinking_end", "done Stop"],
        ),
        (
            "anthropic: signed thinking, text, and a tool call with merged usage",
            ANTHROPIC,
            Reply::sse(&[
                r#"{"type":"message_start","message":{"usage":{"input_tokens":25,"output_tokens":1}}}"#,
                r#"{"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":""}}"#,
                r#"{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"让我想想"}}"#,
                r#"{"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"sig_abc"}}"#,
                r#"{"type":"content_block_stop","index":0}"#,
                r#"{"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}"#,
                r#"{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"答案"}}"#,
                r#"{"type":"content_block_stop","index":1}"#,
                r#"{"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"toolu_1","name":"get_weather"}}"#,
                r#"{"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{\"city\": \"北京\"}"}}"#,
                r#"{"type":"content_block_stop","index":2}"#,
                r#"{"type":"message_delta","delta":{"stop_reason":"tool_use"},"usage":{"output_tokens":40}}"#,
                r#"{"type":"message_stop"}"#,
            ]),
            &[
                "thinking_start",
                "thinking 让我想想",
                "thinking_end sig_abc",
                "text_start",
                "text 答案",
                "text_end",
                "tool_start toolu_1 get_weather",
                r#"tool_delta {"city": "北京"}"#,
                r#"tool_end toolu_1 get_weather {"city":"北京"}"#,
                "done ToolUse 25/40",
            ],
        ),
        (
            "anthropic: unknown and empty parts are skipped and EOF reports partial usage",
            ANTHROPIC,
            Reply::sse(&[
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
            ]),
            &[
                "thinking_start",
                "thinking hm",
                "thinking_end",
                "text_start",
                "text Hi",
                "text_end",
                "tool_start t1 bash",
                r#"tool_delta {"command":"ls"}"#,
                r#"tool_end t1 bash {"command":"ls"}"#,
                "done Stop 5/0",
            ],
        ),
        (
            "anthropic: max_tokens is a length stop",
            ANTHROPIC,
            Reply::sse(&[
                r#"{"type":"message_delta","delta":{"stop_reason":"max_tokens"}}"#,
                r#"{"type":"message_stop"}"#,
            ]),
            &["done Length"],
        ),
        (
            "anthropic: end_turn is a stop",
            ANTHROPIC,
            Reply::sse(&[
                r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"}}"#,
                r#"{"type":"message_stop"}"#,
            ]),
            &["done Stop"],
        ),
        (
            "anthropic: an error event fails the stream",
            ANTHROPIC,
            Reply::sse(&[r#"{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"#]),
            &["error anthropic error: Overloaded"],
        ),
        (
            "gemini: signed thoughts, text, and a function call",
            GEMINI,
            Reply::sse(&[
                r#"{"candidates":[{"content":{"parts":[{"text":"想想","thought":true}]}}]}"#,
                r#"{"candidates":[{"content":{"parts":[{"text":"一下","thought":true,"thoughtSignature":"sig_xyz"}]}}]}"#,
                r#"{"candidates":[{"content":{"parts":[{"text":"答案"}]}}]}"#,
                r#"{"candidates":[{"content":{"parts":[{"functionCall":{"name":"get_weather","args":{"city":"北京"}}}]},"finishReason":"STOP"}],"usageMetadata":{"promptTokenCount":5,"candidatesTokenCount":10}}"#,
            ]),
            &[
                "thinking_start",
                "thinking 想想",
                "thinking 一下",
                "thinking_end sig_xyz",
                "text_start",
                "text 答案",
                "text_end",
                "tool_start call_0 get_weather",
                r#"tool_end call_0 get_weather {"city":"北京"}"#,
                "done ToolUse 5/10",
            ],
        ),
        (
            "gemini: MAX_TOKENS is a length stop and empty parts are skipped",
            GEMINI,
            Reply::sse(&[
                r#"{"candidates":[{"content":{"parts":[{"text":"","thought":true},{"text":"Hi"}]}}]}"#,
                r#"{"candidates":[{"content":{"parts":[{"text":" there"},{"text":""}]},"finishReason":"MAX_TOKENS"}],"usageMetadata":{"candidatesTokenCount":7}}"#,
            ]),
            &["text_start", "text Hi", "text  there", "text_end", "done Length 0/7"],
        ),
        (
            "gemini: STOP is a stop and a thought left open closes at EOF",
            GEMINI,
            Reply::sse(&[
                r#"{"candidates":[{"content":{"parts":[{"text":"hm","thought":true}]},"finishReason":"STOP"}]}"#,
            ]),
            &["thinking_start", "thinking hm", "thinking_end", "done Stop"],
        ),
        (
            "openai: a malformed chunk fails the stream",
            OPENAI,
            Reply::sse(&["{not json"]),
            &["error bad chunk: key must be a string at line 1 column 2"],
        ),
        (
            "anthropic: a malformed event fails the stream",
            ANTHROPIC,
            Reply::sse(&["{not json"]),
            &["error bad event: key must be a string at line 1 column 2"],
        ),
        (
            "gemini: a malformed chunk fails the stream",
            GEMINI,
            Reply::sse(&["{not json"]),
            &["error bad chunk: key must be a string at line 1 column 2"],
        ),
        (
            "a transport failure mid-stream follows the events before it",
            OPENAI,
            Reply::Chunks(vec![
                Ok("data: {\"choices\":[{\"delta\":{\"content\":\"Hi\"}}]}\n\n".to_owned()),
                Err("connection reset".to_owned()),
            ]),
            &["text_start", "text Hi", "error connection reset"],
        ),
        (
            "a refused request fails before streaming",
            GEMINI,
            Reply::Refused("upstream 401: bad key".to_owned()),
            &["refused upstream 401: bad key"],
        ),
    ];
    for (name, format, reply, expected) in cases {
        assert_eq!(stream(&ScriptedTransport::new([reply]), endpoint(format), ask()).await, expected, "{name}");
    }
}

#[tokio::test]
async fn models_are_listed_in_each_format() {
    let cases = [
        (
            Endpoint { api_key: String::new(), ..endpoint(OPENAI) },
            json!({ "data": [{ "id": "gpt-x" }] }),
            "https://api.openai.com/v1/models",
            vec![],
            "gpt-x",
        ),
        (
            Endpoint { base_url: "https://api.anthropic.com/".to_owned(), ..endpoint(ANTHROPIC) },
            json!({ "data": [{ "id": "claude-x" }] }),
            "https://api.anthropic.com/v1/models",
            vec![header("anthropic-version", "2023-06-01"), header("x-api-key", "key")],
            "claude-x",
        ),
        (
            Endpoint { models_path: "/v1/models".to_owned(), ..endpoint(GEMINI) },
            json!({ "models": [{ "name": "models/gemini-x" }, { "name": "tuned" }] }),
            "https://generativelanguage.googleapis.com/v1/models",
            vec![header("x-goog-api-key", "key")],
            "gemini-x tuned",
        ),
        (
            endpoint(OPENAI),
            json!({ "items": [] }),
            "https://api.openai.com/v1/models",
            vec![header("authorization", "Bearer key")],
            "bad model list: missing field `data`",
        ),
        (
            endpoint(GEMINI),
            json!({ "items": [] }),
            "https://generativelanguage.googleapis.com/v1beta/models",
            vec![header("x-goog-api-key", "key")],
            "bad model list: missing field `models`",
        ),
    ];
    for (endpoint, listing, url, headers, expected) in cases {
        let format = endpoint.api_format;
        let transport = ScriptedTransport::new([Reply::body(&listing)]);

        let models = HttpConnector::new(transport.clone()).list_models(endpoint).await;

        assert_eq!(models.map_or_else(|e| e.to_string(), |ids| ids.join(" ")), expected, "{format:?} models");
        assert_eq!(transport.sent(), [Sent { url: url.to_owned(), headers, body: None }], "{format:?} request");
    }
}
