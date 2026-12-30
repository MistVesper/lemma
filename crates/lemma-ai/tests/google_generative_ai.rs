//! Google Generative AI `generateContent` responses and requests the shared
//! client tests leave uncovered.

mod common;

use std::error::Error;

use lemma_ai::{Endpoint, ModelRequest, ResolvedWireParams, StreamEvent};
use lemma_core::{
    ApiFormat, ContentBlock, Failure, FailureReason, StopReason, ThinkingReplay, Usage,
    WebSearchContent, WebSearchSource,
};
use serde_json::json;

use crate::common::{
    ScriptedTransport, Sent, ask, assert_classified, assistant, call, collect, delta, done,
    endpoint, header, text, thinking, tool_result, user,
};

fn non_streaming_request() -> ModelRequest {
    ModelRequest {
        model: "gemini-4-neon".to_owned(),
        messages: vec![user("Hi")],
        wire: ResolvedWireParams {
            stream: Some(false),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[tokio::test]
async fn a_streamed_error_chunk_fails_the_stream() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(
        "data: {\"error\":{\"code\":429,\"message\":\"Resource exhausted\"}}\n\n",
    );

    let result = collect(&transport, endpoint(ApiFormat::GoogleGenerativeAi), ask()).await;

    let Err(error) = result else {
        return Err("accepted a streamed error chunk".into());
    };
    assert_classified(
        &error,
        &Failure::new(FailureReason::RateOrQuota, String::new()),
    );
    assert!(
        error.failure.detail.contains("Resource exhausted"),
        "error: {}",
        error.failure.detail
    );
    Ok(())
}

#[tokio::test]
async fn gemini_ignores_chunks_without_content_or_candidates() -> Result<(), Box<dyn Error>> {
    let sse = concat!(
        "data: {\"candidates\":[{\"finishReason\":\"MAX_TOKENS\"}]}\n\n",
        "data: {\"usageMetadata\":{\"promptTokenCount\":3,\"candidatesTokenCount\":9}}\n\n",
    );
    let transport = ScriptedTransport::streaming(sse);

    let events = collect(&transport, endpoint(ApiFormat::GoogleGenerativeAi), ask()).await?;

    assert_eq!(
        events,
        [done(
            StopReason::Length,
            Some(Usage {
                input: 3,
                output: 9,
                ..Default::default()
            }),
        )],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn gemini_counts_thoughts_as_output_and_tool_results_as_input() -> Result<(), Box<dyn Error>>
{
    let transport = ScriptedTransport::streaming(
        "data: {\"candidates\":[{\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":100,\"toolUsePromptTokenCount\":20,\"cachedContentTokenCount\":64,\"candidatesTokenCount\":30,\"thoughtsTokenCount\":12}}\n\n",
    );

    let events = collect(&transport, endpoint(ApiFormat::GoogleGenerativeAi), ask()).await?;

    let usage = Usage {
        input: 120,
        output: 42,
        cache_read: Some(64),
        cache_write: None,
        reasoning: Some(12),
    };
    assert_eq!(events, [done(StopReason::Stop, Some(usage))]);
    Ok(())
}

#[tokio::test]
async fn a_reply_gemini_gave_up_fails_with_its_finish_reason() -> Result<(), Box<dyn Error>> {
    for (reason, message) in [
        ("MALFORMED_FUNCTION_CALL", Some("unexpected token")),
        ("UNEXPECTED_TOOL_CALL", None),
        ("MALFORMED_RESPONSE", None),
        ("OTHER", None),
    ] {
        let chunk = json!({
            "candidates": [{ "finishReason": reason, "finishMessage": message }],
        });
        let streamed = ScriptedTransport::streaming(&format!("data: {chunk}\n\n"));
        let single = ScriptedTransport::streaming(&chunk.to_string());
        for (transport, request) in [(streamed, ask()), (single, non_streaming_request())] {
            let result =
                collect(&transport, endpoint(ApiFormat::GoogleGenerativeAi), request).await;

            let Err(error) = result else {
                return Err(format!("{reason} ended the reply normally").into());
            };
            assert_eq!(error.failure.reason, FailureReason::ReplyInterrupted);
            let detail = &error.failure.detail;
            assert!(
                detail.contains(reason) && detail.contains(message.unwrap_or_default()),
                "{detail}"
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn gemini_receives_tool_results_and_the_next_user_message_as_one_turn()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("");
    let calls = ["a", "b"].map(|id| ContentBlock::ToolCall(call(id, "read_file", json!({}))));
    let request = ModelRequest {
        messages: vec![
            user("Read both"),
            assistant(calls.into(), StopReason::ToolUse),
            tool_result("a", "read_file", "first", false),
            tool_result("b", "read_file", r#"{"lines":2}"#, false),
            user("Skip the rest"),
            assistant(vec![text("Skipped.")], StopReason::Stop),
            user("Thanks"),
        ],
        ..ask()
    };

    let _ = collect(&transport, endpoint(ApiFormat::GoogleGenerativeAi), request).await;

    let body = transport.sent()[0].body.clone().ok_or("missing body")?;
    let contents = body["contents"].as_array().ok_or("no contents")?;
    let roles: Vec<_> = contents.iter().map(|c| c["role"].clone()).collect();
    assert_eq!(roles, ["user", "model", "user", "model", "user"]);
    assert_eq!(
        contents[2]["parts"],
        json!([
            { "functionResponse": {
                "id": "a", "name": "read_file", "response": { "text": "first" } } },
            { "functionResponse": {
                "id": "b", "name": "read_file", "response": { "lines": 2 } } },
            { "text": "Skip the rest" },
        ])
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
        ..endpoint(ApiFormat::GoogleGenerativeAi)
    };
    let req = ModelRequest {
        model: "gemini-4-neon".to_owned(),
        messages: vec![user("Hi")],
        wire: ResolvedWireParams {
            stream: Some(false),
            thinking_budget: Some(2048),
            ..Default::default()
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
        [delta("ok"), done(StopReason::Stop, None),],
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
        endpoint(ApiFormat::GoogleGenerativeAi),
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
                    ..Default::default()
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
        endpoint(ApiFormat::GoogleGenerativeAi),
        non_streaming_request(),
    )
    .await?;

    assert_eq!(events.len(), 4, "{events:?}");
    let StreamEvent::ToolCallStart {
        id: synth_id,
        name: start_name,
    } = &events[1]
    else {
        return Err(format!("expected ToolCallStart at index 1, got {events:?}").into());
    };
    assert!(
        synth_id.starts_with("call_0_0_") && synth_id.len() == "call_0_0_".len() + 8,
        "unique synthetic id: {synth_id}"
    );
    assert_eq!(start_name, "read_file");
    assert_eq!(
        events[0],
        StreamEvent::ThinkingEnd {
            replay: Some(ThinkingReplay::Gemini {
                thought_signature: "sig_only".to_owned(),
            }),
        }
    );
    assert_eq!(
        events[2..],
        [
            StreamEvent::ToolCallEnd {
                call: call(synth_id, "read_file", json!({ "path": "README.md" })),
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 11,
                    output: 4,
                    ..Default::default()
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
        endpoint(ApiFormat::GoogleGenerativeAi),
        non_streaming_request(),
    )
    .await;

    let Err(error) = result else {
        return Err("accepted an error object".into());
    };
    assert_classified(
        &error,
        &Failure::new(FailureReason::RateOrQuota, String::new()),
    );
    assert!(
        error.failure.detail.contains("Resource exhausted"),
        "error: {}",
        error.failure.detail
    );
    Ok(())
}

#[tokio::test]
async fn a_malformed_non_streaming_body_fails_the_call() -> Result<(), Box<dyn Error>> {
    for body in [r#"[{"candidates":["#, r#"{"candidates":"#] {
        let transport = ScriptedTransport::streaming(body);

        let result = collect(
            &transport,
            endpoint(ApiFormat::GoogleGenerativeAi),
            non_streaming_request(),
        )
        .await;

        let Err(error) = result else {
            return Err(format!("accepted {body}").into());
        };
        assert_classified(
            &error,
            &Failure::new(FailureReason::EndpointMismatch, String::new()),
        );
        assert!(
            error.failure.detail.starts_with("bad gemini json: "),
            "{body}: {}",
            error.failure.detail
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
        wire: ResolvedWireParams {
            stream: Some(true),
            ..Default::default()
        },
        ..Default::default()
    };

    let _ = collect(&transport, endpoint(ApiFormat::GoogleGenerativeAi), req).await;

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
                        {
                            "functionCall": {
                                "id": "call-1",
                                "name": "read_file",
                                "args": { "path": "a.txt" },
                            },
                            "thoughtSignature": "skip_thought_signature_validator",
                        },
                    ] },
                    { "role": "user", "parts": [{ "functionResponse": {
                        "id": "call-1",
                        "name": "read_file",
                        "response": { "lines": 2 },
                    } }] },
                ],
            })),
        }],
        "request"
    );
    Ok(())
}

#[tokio::test]
async fn a_streamed_function_call_keeps_the_id_gemini_assigns() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"id\":\"fc_7\",\"name\":\"get_weather\",\"args\":{\"city\":\"Paris\"}}}]},\"finishReason\":\"STOP\"}]}\n\n",
    );

    let events = collect(&transport, endpoint(ApiFormat::GoogleGenerativeAi), ask()).await?;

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

#[tokio::test]
async fn synthetic_gemini_tool_ids_include_step_index_and_never_collide_across_steps()
-> Result<(), Box<dyn Error>> {
    let sse = "data: {\"candidates\":[{\"content\":{\"parts\":[{\"functionCall\":{\"name\":\"bash\",\"args\":{}}}]},\"finishReason\":\"STOP\"}]}\n\n";
    let mut step0_req = ask();
    step0_req.step = 0;
    let mut step1_req = ask();
    step1_req.step = 1;

    let step0 = collect(
        &ScriptedTransport::streaming(sse),
        endpoint(ApiFormat::GoogleGenerativeAi),
        step0_req,
    )
    .await?;
    let step1 = collect(
        &ScriptedTransport::streaming(sse),
        endpoint(ApiFormat::GoogleGenerativeAi),
        step1_req,
    )
    .await?;

    let (
        Some(StreamEvent::ToolCallStart { id: id0, .. }),
        Some(StreamEvent::ToolCallStart { id: id1, .. }),
    ) = (step0.first(), step1.first())
    else {
        return Err("expected ToolCallStart events".into());
    };
    assert!(id0.starts_with("call_0_0_"), "{id0}");
    assert!(id1.starts_with("call_1_0_"), "{id1}");
    assert_ne!(id0, id1);
    Ok(())
}

#[tokio::test]
async fn gemini_encodes_builtin_google_search_and_url_context_tools() -> Result<(), Box<dyn Error>>
{
    let transport = ScriptedTransport::streaming(
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"ok\"}]},\"finishReason\":\"STOP\"}]}\n\n",
    );
    let mut req = ask();
    req.wire.builtin_web_search = Some(lemma_ai::BuiltinWebSearchWire::Gemini {
        google_search: true,
        url_context: true,
    });

    collect(&transport, endpoint(ApiFormat::GoogleGenerativeAi), req).await?;

    let body = transport.sent()[0].body.clone().ok_or("missing body")?;
    assert_eq!(
        body["tools"],
        json!([
            { "googleSearch": {} },
            { "urlContext": {} },
        ]),
        "builtin gemini search tools encoded"
    );

    let mut none_req = ask();
    none_req.wire.builtin_web_search = Some(lemma_ai::BuiltinWebSearchWire::Gemini {
        google_search: false,
        url_context: false,
    });
    let transport2 = ScriptedTransport::streaming(
        "data: {\"candidates\":[{\"content\":{\"parts\":[{\"text\":\"ok\"}]},\"finishReason\":\"STOP\"}]}\n\n",
    );
    collect(
        &transport2,
        endpoint(ApiFormat::GoogleGenerativeAi),
        none_req,
    )
    .await?;
    let body2 = transport2.sent()[0].body.clone().ok_or("missing body")?;
    assert!(
        body2.get("tools").is_none(),
        "disabled builtin tools omitted"
    );
    Ok(())
}

#[tokio::test]
async fn gemini_discards_negative_token_counters() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(
        "data: {\"candidates\":[{\"finishReason\":\"STOP\"}],\"usageMetadata\":{\"promptTokenCount\":100,\"toolUsePromptTokenCount\":-1,\"cachedContentTokenCount\":-1,\"candidatesTokenCount\":30,\"thoughtsTokenCount\":-1}}\n\n",
    );

    let events = collect(&transport, endpoint(ApiFormat::GoogleGenerativeAi), ask()).await?;

    let usage = Usage {
        input: 100,
        output: 30,
        ..Usage::default()
    };
    assert_eq!(events, [done(StopReason::Stop, Some(usage))]);
    Ok(())
}
