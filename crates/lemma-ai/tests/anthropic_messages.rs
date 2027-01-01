//! Anthropic Messages request encoding, history replay, and single-JSON
//! responses through `LlmClient`.

mod common;

use std::error::Error;

use lemma_ai::{
    BuiltinWebSearchWire, CacheControlWire, ModelRequest, ResolvedWireParams, StreamEvent,
};
use lemma_core::{
    ApiFormat, CapabilityKey, ContentBlock, Failure, FailureReason, Message, StopReason,
    ThinkingReplay, ToolSpec, Usage, WebSearchContent, WebSearchSource,
};
use serde_json::json;

use crate::common::{
    ScriptedTransport, assert_classified, assistant, call, collect, delta, done, endpoint, header,
    text, thinking, tool_result, user,
};

fn json_request() -> ModelRequest {
    ModelRequest {
        model: "claude-opus-5-5".to_owned(),
        messages: vec![user("Hi")],
        ..Default::default()
    }
}

fn stream_request(messages: Vec<Message>) -> ModelRequest {
    ModelRequest {
        model: "claude-opus-5-5".to_owned(),
        messages,
        wire: ResolvedWireParams {
            stream: Some(true),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[tokio::test]
async fn anthropic_omits_optional_web_search_cap_cache_ttl_and_thinking_display()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("data: {\"type\":\"message_stop\"}\n\n");
    let request = ModelRequest {
        model: "claude-opus-5-5".to_owned(),
        messages: vec![user("Search the docs")],
        tools: vec![ToolSpec {
            name: "read_file".to_owned(),
            description: "Read file".to_owned(),
            parameters: json!({ "type": "object" }),
        }],
        wire: ResolvedWireParams {
            stream: Some(true),
            builtin_web_search: Some(BuiltinWebSearchWire::Anthropic { max_uses: None }),
            cache_control: Some(CacheControlWire { ttl: None }),
            thinking: Some("adaptive".to_owned()),
            tool_choice: Some("none".to_owned()),
            ..Default::default()
        },
        ..Default::default()
    };

    let events = collect(&transport, endpoint(ApiFormat::AnthropicMessages), request).await?;

    let sent = transport.sent();
    let body = sent[0].body.as_ref().ok_or("missing body")?;
    assert_eq!(
        body["tools"],
        json!([
            {
                "name": "read_file",
                "description": "Read file",
                "input_schema": { "type": "object" },
            },
            { "type": "web_search_20250305", "name": "web_search" },
        ]),
        "tools"
    );
    assert_eq!(
        body["tool_choice"],
        json!({ "type": "none" }),
        "tool choice"
    );
    assert_eq!(
        body["cache_control"],
        json!({ "type": "ephemeral" }),
        "cache control"
    );
    assert_eq!(body["thinking"], json!({ "type": "adaptive" }), "thinking");
    assert_eq!(events, [done(StopReason::Stop, None)], "events");
    Ok(())
}

#[tokio::test]
async fn anthropic_sends_a_forced_tool_choice_without_the_parallel_flag_when_it_is_unset()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("data: {\"type\":\"message_stop\"}\n\n");
    let request = ModelRequest {
        model: "claude-opus-5-5".to_owned(),
        messages: vec![user("Read the file")],
        tools: vec![ToolSpec {
            name: "read_file".to_owned(),
            description: "Read file".to_owned(),
            parameters: json!({ "type": "object" }),
        }],
        wire: ResolvedWireParams {
            stream: Some(true),
            tool_choice: Some("any".to_owned()),
            ..Default::default()
        },
        ..Default::default()
    };

    collect(&transport, endpoint(ApiFormat::AnthropicMessages), request).await?;

    let body = transport.sent()[0].body.clone().ok_or("missing body")?;
    assert_eq!(body["tool_choice"], json!({ "type": "any" }), "tool choice");
    Ok(())
}

#[tokio::test]
async fn anthropic_replay_drops_server_web_search_blocks_from_history() -> Result<(), Box<dyn Error>>
{
    let transport = ScriptedTransport::streaming("data: {\"type\":\"message_stop\"}\n\n");
    let request = stream_request(vec![
        user("Find the serde docs"),
        assistant(
            vec![
                ContentBlock::WebSearch(WebSearchContent {
                    id: "srvtoolu_1".to_owned(),
                    query: "serde docs".to_owned(),
                    sources: vec![WebSearchSource {
                        title: "serde".to_owned(),
                        url: "https://docs.rs/serde".to_owned(),
                        snippet: String::new(),
                    }],
                }),
                text("Reading it."),
                ContentBlock::ToolCall(call("call-1", "read_file", json!({ "path": "a.txt" }))),
            ],
            StopReason::ToolUse,
        ),
        tool_result("call-1", "read_file", "ok", false),
    ]);

    let events = collect(&transport, endpoint(ApiFormat::AnthropicMessages), request).await?;

    let sent = transport.sent();
    let body = sent[0].body.as_ref().ok_or("missing body")?;
    assert_eq!(
        body["messages"],
        json!([
            { "role": "user", "content": "Find the serde docs" },
            {
                "role": "assistant",
                "content": [
                    { "type": "text", "text": "Reading it." },
                    {
                        "type": "tool_use",
                        "id": "call-1",
                        "name": "read_file",
                        "input": { "path": "a.txt" },
                    },
                ],
            },
            {
                "role": "user",
                "content": [{
                    "type": "tool_result",
                    "tool_use_id": "call-1",
                    "content": "ok",
                    "is_error": false,
                }],
            },
        ]),
        "replayed history"
    );
    assert_eq!(events, [done(StopReason::Stop, None)], "events");
    Ok(())
}

#[tokio::test]
async fn anthropic_json_rejects_a_malformed_body_and_reports_an_error_payload()
-> Result<(), Box<dyn Error>> {
    let malformed = ScriptedTransport::streaming("{not json");

    let result = collect(
        &malformed,
        endpoint(ApiFormat::AnthropicMessages),
        json_request(),
    )
    .await;

    let Err(error) = result else {
        return Err("a malformed body was accepted".into());
    };
    assert_classified(
        &error,
        &Failure::new(FailureReason::EndpointMismatch, String::new()),
    );
    assert!(
        error.failure.detail.starts_with("bad anthropic json: "),
        "malformed body: {}",
        error.failure.detail
    );

    let failing = ScriptedTransport::streaming(
        &json!({
            "type": "error",
            "error": { "type": "overloaded_error", "message": "Overloaded" },
        })
        .to_string(),
    );

    let result = collect(
        &failing,
        endpoint(ApiFormat::AnthropicMessages),
        json_request(),
    )
    .await;

    let Err(error) = result else {
        return Err("an error payload was accepted".into());
    };
    assert_classified(
        &error,
        &Failure::new(FailureReason::ProviderFailure, String::new()),
    );
    assert!(
        error.failure.detail.contains("Overloaded"),
        "error payload: {}",
        error.failure.detail
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_json_defaults_the_stop_reason_and_drops_tokenless_usage()
-> Result<(), Box<dyn Error>> {
    let tool_payload = json!({
        "type": "message",
        "content": [{
            "type": "tool_use",
            "id": "toolu_1",
            "name": "read_file",
            "input": { "path": "a.txt" },
        }],
        "usage": { "cache_read_input_tokens": 12 },
    })
    .to_string();
    let tool_transport = ScriptedTransport::streaming(&tool_payload);

    let tool_events = collect(
        &tool_transport,
        endpoint(ApiFormat::AnthropicMessages),
        json_request(),
    )
    .await?;

    assert_eq!(
        tool_events,
        [
            StreamEvent::ToolCallStart {
                id: "toolu_1".to_owned(),
                name: "read_file".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"path":"a.txt"}"#.to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: call("toolu_1", "read_file", json!({ "path": "a.txt" })),
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 12,
                    output: 0,
                    cache_read: Some(12),
                    ..Default::default()
                })
            ),
        ],
        "tool call without a stop reason reports its cache-read input tokens"
    );

    let text_payload = json!({
        "type": "message",
        "content": [{ "type": "text", "text": "Hi" }],
    })
    .to_string();
    let text_transport = ScriptedTransport::streaming(&text_payload);

    let text_events = collect(
        &text_transport,
        endpoint(ApiFormat::AnthropicMessages),
        json_request(),
    )
    .await?;

    assert_eq!(
        text_events,
        [
            StreamEvent::TextStart,
            delta("Hi"),
            StreamEvent::TextEnd,
            done(StopReason::Stop, None),
        ],
        "text without a stop reason"
    );

    let tokenless_payload = json!({
        "type": "message",
        "content": [{ "type": "text", "text": "Hi" }],
        "usage": {},
    })
    .to_string();
    let tokenless_transport = ScriptedTransport::streaming(&tokenless_payload);

    let tokenless_events = collect(
        &tokenless_transport,
        endpoint(ApiFormat::AnthropicMessages),
        json_request(),
    )
    .await?;

    assert_eq!(
        tokenless_events,
        [
            StreamEvent::TextStart,
            delta("Hi"),
            StreamEvent::TextEnd,
            done(StopReason::Stop, None),
        ],
        "a usage without any token field is dropped"
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_json_usage_counts_cache_creation_and_cache_read_input_tokens()
-> Result<(), Box<dyn Error>> {
    let payload = json!({
        "type": "message",
        "content": [{ "type": "text", "text": "Hi" }],
        "usage": {
            "input_tokens": 10,
            "cache_creation_input_tokens": 7,
            "cache_read_input_tokens": 3,
            "output_tokens": 42,
        },
    })
    .to_string();
    let transport = ScriptedTransport::streaming(&payload);

    let events = collect(
        &transport,
        endpoint(ApiFormat::AnthropicMessages),
        json_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::TextStart,
            delta("Hi"),
            StreamEvent::TextEnd,
            done(
                StopReason::Stop,
                Some(Usage {
                    input: 20,
                    output: 42,
                    cache_read: Some(3),
                    cache_write: Some(7),
                    reasoning: None,
                })
            ),
        ],
        "JSON usage sums uncached, cache-creation, and cache-read input tokens"
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_json_ignores_empty_blocks_and_unknown_block_kinds() -> Result<(), Box<dyn Error>>
{
    let payload = json!({
        "type": "message",
        "content": [
            { "type": "thinking", "thinking": "", "signature": "sig_1" },
            { "type": "redacted_thinking", "data": "" },
            {
                "type": "server_tool_use",
                "id": "srvtoolu_1",
                "name": "code_execution",
                "input": { "code": "print(1)" },
            },
            { "type": "text", "text": "" },
            { "type": "tool_use", "id": "toolu_1", "name": "list_files" },
            { "type": "mcp_tool_use", "id": "mcp_1", "name": "search", "input": {} },
        ],
        "stop_reason": "tool_use",
        "usage": { "input_tokens": 3, "output_tokens": 4 },
    })
    .to_string();
    let transport = ScriptedTransport::streaming(&payload);

    let events = collect(
        &transport,
        endpoint(ApiFormat::AnthropicMessages),
        json_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::Anthropic {
                    signature: "sig_1".to_owned(),
                }),
            },
            StreamEvent::ToolCallStart {
                id: "toolu_1".to_owned(),
                name: "list_files".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: "{}".to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: call("toolu_1", "list_files", json!({})),
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 3,
                    output: 4,
                    ..Default::default()
                })
            ),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_json_settles_searches_with_fallback_queries_and_deduplicated_sources()
-> Result<(), Box<dyn Error>> {
    let payload = json!({
        "type": "message",
        "content": [
            {
                "type": "server_tool_use",
                "id": "srvtoolu_1",
                "name": "deepseek_web_search",
                "input": {
                    "action": "read_url",
                    "queries": [],
                    "url": "https://docs.rs/serde",
                },
            },
            {
                "type": "web_search_tool_result",
                "tool_use_id": "srvtoolu_1",
                "content": [
                    { "type": "web_search_result", "title": "Unlinked" },
                    {
                        "type": "web_search_result",
                        "title": "serde",
                        "url": "https://docs.rs/serde",
                        "snippet": "Serde documentation",
                    },
                    {
                        "type": "web_search_result",
                        "title": "serde again",
                        "url": "https://docs.rs/serde",
                    },
                    {
                        "type": "web_search_result",
                        "url": "https://crates.io/crates/serde",
                        "page_age": "2d",
                    },
                ],
            },
            {
                "type": "server_tool_use",
                "id": "srvtoolu_2",
                "name": "web_search",
                "input": { "query": "rust 2026" },
            },
            {
                "type": "web_search_tool_result",
                "tool_use_id": "srvtoolu_2",
                "content": {
                    "type": "web_search_tool_result_error",
                    "error_code": "max_uses_exceeded",
                },
            },
            {
                "type": "server_tool_use",
                "id": "srvtoolu_3",
                "name": "web_search",
                "input": { "query": "cargo nextest" },
            },
        ],
        "stop_reason": "end_turn",
    })
    .to_string();
    let transport = ScriptedTransport::streaming(&payload);

    let events = collect(
        &transport,
        endpoint(ApiFormat::AnthropicMessages),
        json_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::WebSearchStart {
                id: "srvtoolu_1".to_owned(),
                query: "https://docs.rs/serde".to_owned(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "srvtoolu_1".to_owned(),
                    query: "https://docs.rs/serde".to_owned(),
                    sources: vec![
                        WebSearchSource {
                            title: "serde".to_owned(),
                            url: "https://docs.rs/serde".to_owned(),
                            snippet: "Serde documentation".to_owned(),
                        },
                        WebSearchSource {
                            title: "https://crates.io/crates/serde".to_owned(),
                            url: "https://crates.io/crates/serde".to_owned(),
                            snippet: "2d".to_owned(),
                        },
                    ],
                },
            },
            StreamEvent::WebSearchStart {
                id: "srvtoolu_2".to_owned(),
                query: "rust 2026".to_owned(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "srvtoolu_2".to_owned(),
                    query: "rust 2026".to_owned(),
                    sources: Vec::new(),
                },
            },
            StreamEvent::WebSearchStart {
                id: "srvtoolu_3".to_owned(),
                query: "cargo nextest".to_owned(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "srvtoolu_3".to_owned(),
                    query: "cargo nextest".to_owned(),
                    sources: Vec::new(),
                },
            },
            done(StopReason::Stop, None),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_stream_ignores_foreign_server_tools_and_unknown_blocks()
-> Result<(), Box<dyn Error>> {
    let lines = [
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"server_tool_use","id":"srvtoolu_1","name":"code_execution","input":{}}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"code\":\"print(1)\"}"}}"#,
        r#"{"type":"content_block_stop","index":0}"#,
        r#"{"type":"content_block_start","index":1,"content_block":{"type":"mcp_tool_use","id":"mcp_1","name":"search","input":{}}}"#,
        r#"{"type":"content_block_stop","index":1}"#,
        r#"{"type":"content_block_start","index":2,"content_block":{"type":"text"}}"#,
        r#"{"type":"content_block_delta","index":2,"delta":{"type":"text_delta","text":"Ran it."}}"#,
        r#"{"type":"content_block_stop","index":2}"#,
        r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"}}"#,
        r#"{"type":"message_stop"}"#,
    ];
    let sse: String = lines
        .iter()
        .map(|line| format!("data: {line}\n\n"))
        .collect();
    let transport = ScriptedTransport::streaming(&sse);
    let request = stream_request(vec![user("Run it")]);

    let events = collect(&transport, endpoint(ApiFormat::AnthropicMessages), request).await?;

    assert_eq!(
        events,
        [
            StreamEvent::TextStart,
            delta("Ran it."),
            StreamEvent::TextEnd,
            done(StopReason::Stop, None),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_stream_takes_a_search_query_from_the_streamed_input_or_the_start_event()
-> Result<(), Box<dyn Error>> {
    let lines = [
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"server_tool_use","id":"srvtoolu_1","name":"web_search","input":{}}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"query\":\"serde derive\"}"}}"#,
        r#"{"type":"content_block_stop","index":0}"#,
        r#"{"type":"content_block_start","index":1,"content_block":{"type":"web_search_tool_result","tool_use_id":"srvtoolu_1","content":[{"type":"web_search_result","title":"Derive","url":"https://serde.rs/derive.html"}]}}"#,
        r#"{"type":"content_block_stop","index":1}"#,
        r#"{"type":"content_block_start","index":2,"content_block":{"type":"server_tool_use","id":"srvtoolu_2","name":"web_search","input":{"query":"serde rename"}}}"#,
        r#"{"type":"content_block_stop","index":2}"#,
        r#"{"type":"content_block_start","index":3,"content_block":{"type":"web_search_tool_result","tool_use_id":"srvtoolu_2","content":[]}}"#,
        r#"{"type":"content_block_stop","index":3}"#,
        r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"}}"#,
        r#"{"type":"message_stop"}"#,
    ];
    let sse: String = lines
        .iter()
        .map(|line| format!("data: {line}\n\n"))
        .collect();
    let transport = ScriptedTransport::streaming(&sse);
    let request = stream_request(vec![user("How do I derive and rename?")]);

    let events = collect(&transport, endpoint(ApiFormat::AnthropicMessages), request).await?;

    assert_eq!(
        events,
        [
            StreamEvent::WebSearchStart {
                id: "srvtoolu_1".to_owned(),
                query: String::new(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "srvtoolu_1".to_owned(),
                    query: "serde derive".to_owned(),
                    sources: vec![WebSearchSource {
                        title: "Derive".to_owned(),
                        url: "https://serde.rs/derive.html".to_owned(),
                        snippet: String::new(),
                    }],
                },
            },
            StreamEvent::WebSearchStart {
                id: "srvtoolu_2".to_owned(),
                query: "serde rename".to_owned(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "srvtoolu_2".to_owned(),
                    query: "serde rename".to_owned(),
                    sources: Vec::new(),
                },
            },
            done(StopReason::Stop, None),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn anthropic_stream_usage_counts_cache_creation_and_cache_read_input_tokens()
-> Result<(), Box<dyn Error>> {
    let lines = [
        r#"{"type":"message_start","message":{"usage":{"input_tokens":10,"cache_creation_input_tokens":7,"cache_read_input_tokens":3,"output_tokens":1}}}"#,
        r#"{"type":"content_block_start","index":0,"content_block":{"type":"text"}}"#,
        r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hi"}}"#,
        r#"{"type":"content_block_stop","index":0}"#,
        r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":42}}"#,
        r#"{"type":"message_stop"}"#,
    ];
    let sse: String = lines
        .iter()
        .map(|line| format!("data: {line}\n\n"))
        .collect();
    let transport = ScriptedTransport::streaming(&sse);
    let request = stream_request(vec![user("Hi")]);

    let events = collect(&transport, endpoint(ApiFormat::AnthropicMessages), request).await?;

    assert_eq!(
        events,
        [
            StreamEvent::TextStart,
            delta("Hi"),
            StreamEvent::TextEnd,
            done(
                StopReason::Stop,
                Some(Usage {
                    input: 20,
                    output: 42,
                    cache_read: Some(3),
                    cache_write: Some(7),
                    reasoning: None,
                })
            ),
        ],
        "usage sums uncached, cache-creation, and cache-read input tokens"
    );
    Ok(())
}

#[tokio::test]
async fn a_final_usage_replaces_only_the_counters_it_repeats() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(concat!(
        "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":10,\"cache_creation_input_tokens\":7,\"cache_read_input_tokens\":3,\"output_tokens\":1}}}\n\n",
        "data: {\"type\":\"message_delta\",\"delta\":{},\"usage\":{\"input_tokens\":15,\"cache_read_input_tokens\":null,\"output_tokens\":42}}\n\n",
        "data: {\"type\":\"message_stop\"}\n\n",
    ));
    let request = stream_request(vec![user("Hi")]);

    let events = collect(&transport, endpoint(ApiFormat::AnthropicMessages), request).await?;

    let usage = Usage {
        input: 25,
        output: 42,
        cache_read: Some(3),
        cache_write: Some(7),
        reasoning: None,
    };
    assert_eq!(events, [done(StopReason::Stop, Some(usage))]);
    Ok(())
}

#[tokio::test]
async fn thinking_blocks_are_bound_only_while_the_request_thinks() -> Result<(), Box<dyn Error>> {
    const BINDING: &str = "thinking-binding-controls-2026-08-01";
    let word = |value: &str| Some(value.to_owned());
    let bound = json!({ "prefix_mismatch_behavior": "drop_block" });
    for (thinking, display, speed, beta, body_thinking) in [
        (
            word("adaptive"),
            None,
            None,
            Some(BINDING.to_owned()),
            json!({ "type": "adaptive", "block_binding": bound }),
        ),
        (
            None,
            word("summarized"),
            word("fast"),
            Some(format!("fast-mode-2026-02-01,{BINDING}")),
            json!({ "type": "adaptive", "display": "summarized", "block_binding": bound }),
        ),
        (
            word("disabled"),
            None,
            None,
            None,
            json!({ "type": "disabled" }),
        ),
        (None, None, None, None, json!(null)),
    ] {
        let transport = ScriptedTransport::streaming("data: {\"type\":\"message_stop\"}\n\n");
        let request = ModelRequest {
            capabilities: vec![CapabilityKey::ThinkingBlockBinding],
            wire: ResolvedWireParams {
                stream: Some(true),
                thinking,
                thinking_display: display,
                speed,
                ..Default::default()
            },
            ..json_request()
        };

        collect(&transport, endpoint(ApiFormat::AnthropicMessages), request).await?;

        let sent = &transport.sent()[0];
        let mut headers = vec![
            header("anthropic-version", "2023-06-01"),
            header("x-api-key", "key"),
        ];
        headers.extend(beta.map(|beta| header("anthropic-beta", &beta)));
        assert_eq!(sent.headers, headers, "{body_thinking}");
        let body = sent.body.as_ref().ok_or("missing body")?;
        assert_eq!(body["thinking"], body_thinking);
    }
    Ok(())
}

#[tokio::test]
async fn thinking_fields_are_sent_as_configured_for_every_thinking_type()
-> Result<(), Box<dyn Error>> {
    for kind in ["adaptive", "enabled", "disabled", "between_tools"] {
        let transport = ScriptedTransport::streaming("data: {\"type\":\"message_stop\"}\n\n");
        let request = ModelRequest {
            wire: ResolvedWireParams {
                stream: Some(true),
                thinking: Some(kind.to_owned()),
                thinking_display: Some("summarized".to_owned()),
                thinking_budget_tokens: Some(2048),
                ..Default::default()
            },
            ..json_request()
        };

        collect(&transport, endpoint(ApiFormat::AnthropicMessages), request).await?;

        let body = transport.sent()[0].body.clone().ok_or("missing body")?;
        assert_eq!(
            body["thinking"],
            json!({ "type": kind, "budget_tokens": 2048, "display": "summarized" })
        );
    }
    Ok(())
}

#[tokio::test]
async fn unsigned_thinking_is_replayed_to_a_model_that_requires_reasoning()
-> Result<(), Box<dyn Error>> {
    let foreign = ThinkingReplay::Gemini {
        thought_signature: "g_sig".to_owned(),
    };
    let tool_use = json!({ "type": "tool_use", "id": "c1", "name": "bash", "input": {} });
    let unsigned = |text: &str| json!({ "type": "thinking", "thinking": text, "signature": "" });
    for (thinking_kind, first, second, last) in [
        (
            "enabled",
            json!([unsigned("plan"), unsigned("check"), tool_use]),
            json!([unsigned(""), { "type": "text", "text": "Again." }, tool_use]),
            json!([unsigned("sum up"), { "type": "text", "text": "Done." }]),
        ),
        (
            "disabled",
            json!([tool_use]),
            json!([{ "type": "text", "text": "Again." }, tool_use]),
            json!("Done."),
        ),
    ] {
        let transport = ScriptedTransport::streaming("data: {\"type\":\"message_stop\"}\n\n");
        let bash = || ContentBlock::ToolCall(call("c1", "bash", json!({})));
        let request = ModelRequest {
            messages: vec![
                user("Hi"),
                assistant(
                    vec![
                        thinking("plan", None),
                        thinking("check", Some(foreign.clone())),
                        bash(),
                    ],
                    StopReason::ToolUse,
                ),
                assistant(vec![text("Again."), bash()], StopReason::ToolUse),
                assistant(
                    vec![thinking("sum up", None), text("Done.")],
                    StopReason::Stop,
                ),
                assistant(vec![text("Anything else?")], StopReason::Stop),
            ],
            capabilities: vec![CapabilityKey::AlwaysReplayReasoning],
            wire: ResolvedWireParams {
                stream: Some(true),
                thinking: Some(thinking_kind.to_owned()),
                ..Default::default()
            },
            ..json_request()
        };

        collect(&transport, endpoint(ApiFormat::AnthropicMessages), request).await?;

        let body = transport.sent()[0].body.clone().ok_or("missing body")?;
        let sent = &body["messages"];
        assert_eq!(sent[1]["content"], first, "{thinking_kind}");
        assert_eq!(sent[2]["content"], second, "{thinking_kind}");
        assert_eq!(sent[3]["content"], last, "{thinking_kind}");
        assert_eq!(sent[4]["content"], "Anything else?", "{thinking_kind}");
    }
    Ok(())
}

#[tokio::test]
async fn tool_call_ids_anthropic_rejects_are_replaced_without_collisions()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("data: {\"type\":\"message_stop\"}\n\n");
    let long = "x".repeat(70);
    let longer = "x".repeat(71);
    let ids = [
        "functions.bash:0",
        "functions_bash_0",
        &long,
        &longer,
        "",
        "toolu_1",
    ];
    let calls = ids.map(|id| ContentBlock::ToolCall(call(id, "bash", json!({}))));
    let mut messages = vec![user("Hi"), assistant(calls.into(), StopReason::ToolUse)];
    messages.extend(ids.map(|id| tool_result(id, "bash", "ok", false)));

    let request = stream_request(messages);
    collect(&transport, endpoint(ApiFormat::AnthropicMessages), request).await?;

    let body = transport.sent()[0].body.clone().ok_or("missing body")?;
    let sent = body["messages"].as_array().ok_or("no messages")?;
    let expected = [
        "functions_bash_0".to_owned(),
        "functions_bash_0_2".to_owned(),
        "x".repeat(64),
        format!("{}_2", "x".repeat(62)),
        "_".to_owned(),
        "toolu_1".to_owned(),
    ];
    for (index, id) in expected.iter().enumerate() {
        assert_eq!(sent[1]["content"][index]["id"], json!(id));
        assert_eq!(sent[2 + index]["content"][0]["tool_use_id"], json!(id));
    }
    Ok(())
}

#[tokio::test]
async fn whitespace_only_text_blocks_are_not_sent() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("data: {\"type\":\"message_stop\"}\n\n");
    let request = stream_request(vec![
        Message::User {
            content: vec![text(" \n"), text("Hi")],
            context_update: None,
        },
        assistant(
            vec![
                text("\n\n"),
                ContentBlock::ToolCall(call("c1", "bash", json!({}))),
            ],
            StopReason::ToolUse,
        ),
        tool_result("c1", "bash", "ok", false),
        assistant(vec![text("\n"), text("Done.")], StopReason::Stop),
    ]);

    collect(&transport, endpoint(ApiFormat::AnthropicMessages), request).await?;

    let body = transport.sent()[0].body.clone().ok_or("missing body")?;
    let sent = &body["messages"];
    assert_eq!(sent[0]["content"], "Hi");
    assert_eq!(
        sent[1]["content"],
        json!([{ "type": "tool_use", "id": "c1", "name": "bash", "input": {} }])
    );
    assert_eq!(sent[3]["content"], "Done.");
    Ok(())
}

#[tokio::test]
async fn a_tool_use_block_without_an_id_or_a_name_is_an_endpoint_mismatch()
-> Result<(), Box<dyn Error>> {
    for block in [
        json!({ "type": "tool_use", "name": "bash", "input": {} }),
        json!({ "type": "tool_use", "id": "", "name": "bash", "input": {} }),
        json!({ "type": "tool_use", "id": "c1", "input": {} }),
        json!({ "type": "tool_use", "id": "c1", "name": "", "input": {} }),
    ] {
        let start = json!({ "type": "content_block_start", "index": 0, "content_block": block });
        let snapshot = json!({ "type": "message", "content": [block] });
        for (body, request) in [
            (
                format!("data: {start}\n\ndata: {{\"type\":\"message_stop\"}}\n\n"),
                stream_request(vec![user("Hi")]),
            ),
            (snapshot.to_string(), json_request()),
        ] {
            let result = collect(
                &ScriptedTransport::streaming(&body),
                endpoint(ApiFormat::AnthropicMessages),
                request,
            )
            .await;

            let Err(error) = result else {
                return Err(format!("accepted {body}").into());
            };
            assert_eq!(
                error.failure,
                Failure::new(
                    FailureReason::EndpointMismatch,
                    "anthropic tool_use block missing id or name".to_owned()
                ),
                "{body}"
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn anthropic_discards_negative_token_counters() -> Result<(), Box<dyn Error>> {
    let body = json!({
        "type": "message",
        "content": [],
        "usage": {
            "input_tokens": 10,
            "cache_creation_input_tokens": -1,
            "cache_read_input_tokens": -1,
            "output_tokens": -1,
        },
    });

    let events = collect(
        &ScriptedTransport::streaming(&body.to_string()),
        endpoint(ApiFormat::AnthropicMessages),
        json_request(),
    )
    .await?;

    let usage = Usage {
        input: 10,
        ..Usage::default()
    };
    assert_eq!(events, [done(StopReason::Stop, Some(usage))]);
    Ok(())
}
