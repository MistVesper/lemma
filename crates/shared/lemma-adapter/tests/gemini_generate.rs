//! Gemini `generateContent` responses and requests the shared connector tests leave uncovered.

mod common;

use std::error::Error;

use lemma_core::{
    ContentBlock, StopReason, StreamEvent, ThinkingReplay, Usage, WebSearchContent, WebSearchSource,
};
use lemma_model::{ApiFormat, Endpoint, GeminiOptions, GeminiRequest, ModelRequest};
use serde_json::json;

use crate::common::{
    ScriptedTransport, Sent, ask, assistant, call, collect, delta, done, endpoint, header, text,
    thinking, tool_result, user,
};

fn non_streaming_request() -> ModelRequest {
    ModelRequest {
        model: "gemini-4-neon".to_owned(),
        messages: vec![user("Hi")],
        gemini: GeminiRequest {
            options: GeminiOptions {
                stream: Some(false),
                ..Default::default()
            },
        },
        ..Default::default()
    }
}

#[tokio::test]
async fn a_streamed_error_chunk_fails_the_stream() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(
        "data: {\"error\":{\"code\":429,\"message\":\"Resource exhausted\"}}\n\n",
    );

    let result = collect(&transport, endpoint(ApiFormat::Gemini), ask()).await;

    let Err(error) = result else {
        return Err("accepted a streamed error chunk".into());
    };
    assert_eq!(error.message, "gemini error: Resource exhausted", "error");
    Ok(())
}

#[tokio::test]
async fn gemini_ignores_chunks_without_content_or_candidates() -> Result<(), Box<dyn Error>> {
    let sse = concat!(
        "data: {\"candidates\":[{\"finishReason\":\"MAX_TOKENS\"}]}\n\n",
        "data: {\"usageMetadata\":{\"promptTokenCount\":3,\"candidatesTokenCount\":9}}\n\n",
    );
    let transport = ScriptedTransport::streaming(sse);

    let events = collect(&transport, endpoint(ApiFormat::Gemini), ask()).await?;

    assert_eq!(
        events,
        [done(
            StopReason::Length,
            Some(Usage {
                input: 3,
                output: 9,
            }),
        )],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn a_non_streaming_call_rewrites_a_custom_streaming_path_and_sends_the_thinking_budget()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(
        r#"{"candidates":[{"content":{"parts":[{"text":"ok"}]},"finishReason":"STOP"}]}"#,
    );
    let custom_endpoint = Endpoint {
        api_path: "/v1beta/models/{model}:streamGenerateContent?alt=sse".to_owned(),
        ..endpoint(ApiFormat::Gemini)
    };
    let req = ModelRequest {
        model: "gemini-4-neon".to_owned(),
        messages: vec![user("Hi")],
        gemini: GeminiRequest {
            options: GeminiOptions {
                stream: Some(false),
                thinking_budget: Some(2048),
                ..Default::default()
            },
        },
        ..Default::default()
    };

    let events = collect(&transport, custom_endpoint, req).await?;

    assert_eq!(
        transport.sent(),
        [Sent {
            url: "https://generativelanguage.googleapis.com/v1beta/models/gemini-4-neon:generateContent"
                .to_owned(),
            headers: vec![header("x-goog-api-key", "key")],
            body: Some(json!({
                "contents": [{ "role": "user", "parts": [{ "text": "Hi" }] }],
                "generationConfig": { "thinkingConfig": { "thinkingBudget": 2048 } },
            })),
        }],
        "request"
    );
    assert_eq!(
        events,
        [
            StreamEvent::TextStart,
            delta("ok"),
            StreamEvent::TextEnd,
            done(StopReason::Stop, None),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn a_non_streaming_json_array_collects_grounding_from_server_tool_calls_and_metadata()
-> Result<(), Box<dyn Error>> {
    let body = r#"[
        {"candidates":[{"content":{"parts":[{"toolCall":{"args":{"urls":["https://docs.example/api"]}}}]}}]},
        {"candidates":[{"content":{"parts":[{"toolCall":{}}]},"groundingMetadata":{"webSearchQueries":["gemini docs"],"groundingChunks":[{"retrievedContext":{"text":"API reference"}},{"web":{"uri":"https://docs.example/api","title":"API reference"}}]}}]},
        {"candidates":[{"urlContextMetadata":{"urlMetadata":[{"retrievedUrl":null}]}}]},
        {"usageMetadata":{"promptTokenCount":7,"candidatesTokenCount":3}}
    ]"#;
    let transport = ScriptedTransport::streaming(body);

    let events = collect(
        &transport,
        endpoint(ApiFormat::Gemini),
        non_streaming_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::WebSearchStart {
                id: "grounding_0".to_owned(),
                query: "https://docs.example/api, gemini docs".to_owned(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "grounding_0".to_owned(),
                    query: "https://docs.example/api, gemini docs".to_owned(),
                    sources: vec![WebSearchSource {
                        title: "https://docs.example/api".to_owned(),
                        url: "https://docs.example/api".to_owned(),
                        snippet: String::new(),
                    }],
                },
            },
            done(
                StopReason::Stop,
                Some(Usage {
                    input: 7,
                    output: 3,
                }),
            ),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn non_streaming_parts_without_text_emit_only_their_signature_and_call()
-> Result<(), Box<dyn Error>> {
    let body = r#"{"candidates":[{"content":{"parts":[{"thought":true,"thoughtSignature":"sig_only"},{"thought":true},{"text":""},{"functionCall":{"name":"read_file","args":{"path":"README.md"}}}]},"finishReason":"MAX_TOKENS"}],"usageMetadata":{"promptTokenCount":11,"candidatesTokenCount":4}}"#;
    let transport = ScriptedTransport::streaming(body);

    let events = collect(
        &transport,
        endpoint(ApiFormat::Gemini),
        non_streaming_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::Gemini {
                    thought_signature: "sig_only".to_owned(),
                }),
            },
            StreamEvent::ToolCallStart {
                id: "call_0".to_owned(),
                name: "read_file".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"path":"README.md"}"#.to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: call("call_0", "read_file", json!({ "path": "README.md" })),
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 11,
                    output: 4,
                }),
            ),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn a_non_streaming_error_object_fails_the_call() -> Result<(), Box<dyn Error>> {
    let transport =
        ScriptedTransport::streaming(r#"{"error":{"code":429,"message":"Resource exhausted"}}"#);

    let result = collect(
        &transport,
        endpoint(ApiFormat::Gemini),
        non_streaming_request(),
    )
    .await;

    let Err(error) = result else {
        return Err("accepted an error object".into());
    };
    assert_eq!(error.message, "gemini error: Resource exhausted", "error");
    Ok(())
}

#[tokio::test]
async fn a_malformed_non_streaming_body_fails_the_call() -> Result<(), Box<dyn Error>> {
    for body in [r#"[{"candidates":["#, r#"{"candidates":"#] {
        let transport = ScriptedTransport::streaming(body);

        let result = collect(
            &transport,
            endpoint(ApiFormat::Gemini),
            non_streaming_request(),
        )
        .await;

        let Err(error) = result else {
            return Err(format!("accepted {body}").into());
        };
        assert!(
            error.message.starts_with("bad gemini json: "),
            "{body}: {error}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn gemini_skips_empty_text_and_web_search_blocks_in_structured_assistant_turns()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("");
    let req = ModelRequest {
        model: "m".to_owned(),
        messages: vec![
            user("Hi"),
            assistant(
                vec![
                    thinking(
                        "plan",
                        Some(ThinkingReplay::Gemini {
                            thought_signature: "sig".to_owned(),
                        }),
                    ),
                    text(""),
                    ContentBlock::WebSearch(WebSearchContent {
                        id: "grounding_0".to_owned(),
                        query: "gemini docs".to_owned(),
                        sources: vec![WebSearchSource {
                            title: "API reference".to_owned(),
                            url: "https://docs.example/api".to_owned(),
                            snippet: String::new(),
                        }],
                    }),
                    ContentBlock::ToolCall(call("call-1", "read_file", json!({ "path": "a.txt" }))),
                ],
                StopReason::ToolUse,
            ),
            tool_result("call-1", "read_file", r#"{"lines":2}"#, false),
        ],
        gemini: GeminiRequest {
            options: GeminiOptions {
                stream: Some(true),
                ..Default::default()
            },
        },
        ..Default::default()
    };

    let events = collect(&transport, endpoint(ApiFormat::Gemini), req).await?;

    assert_eq!(
        transport.sent(),
        [Sent {
            url: "https://generativelanguage.googleapis.com/v1beta/models/m:streamGenerateContent?alt=sse"
                .to_owned(),
            headers: vec![header("x-goog-api-key", "key")],
            body: Some(json!({
                "contents": [
                    { "role": "user", "parts": [{ "text": "Hi" }] },
                    { "role": "model", "parts": [
                        { "thought": true, "text": "plan", "thoughtSignature": "sig" },
                        { "functionCall": { "name": "read_file", "args": { "path": "a.txt" } } },
                    ] },
                    { "role": "user", "parts": [{ "functionResponse": {
                        "name": "read_file",
                        "response": { "lines": 2 },
                    } }] },
                ],
            })),
        }],
        "request"
    );
    assert_eq!(events, [done(StopReason::Stop, None)], "events");
    Ok(())
}

#[tokio::test]
async fn a_streamed_function_call_keeps_the_id_gemini_assigns() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"id\":\"fc_7\",\"name\":\"get_weather\",\"args\":{\"city\":\"Paris\"}}}]},\"finishReason\":\"STOP\"}]}\n\n",
    );

    let events = collect(&transport, endpoint(ApiFormat::Gemini), ask()).await?;

    assert_eq!(
        events,
        [
            StreamEvent::ToolCallStart {
                id: "fc_7".to_owned(),
                name: "get_weather".to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: call("fc_7", "get_weather", json!({ "city": "Paris" })),
            },
            done(StopReason::ToolUse, None),
        ],
        "events"
    );
    Ok(())
}
