//! OpenAI-compatible Chat Completions responses: single JSON bodies, citation
//! bookkeeping, and the option objects sent without their sub-fields.

mod common;

use std::error::Error;

use lemma_core::{
    ApiFormat, BuiltinWebSearchWire, ContentBlock, ModelRequest, PromptCacheWire,
    ResolvedWireParams, StopReason, StreamEvent, ToolCall, Usage, WebSearchContent,
    WebSearchSource, failure,
};
use lemma_proto::lemma::v1::{failed_precondition, unavailable};
use serde_json::json;

use crate::common::{
    ScriptedTransport, assert_classified, assistant, call, collect, delta, done, endpoint,
    tool_result, user,
};

fn json_request() -> ModelRequest {
    ModelRequest {
        model: "m".to_owned(),
        messages: vec![user("Hi")],
        wire: ResolvedWireParams {
            stream: Some(false),
            ..Default::default()
        },
        ..Default::default()
    }
}

#[tokio::test]
async fn openai_chat_json_emits_only_real_tool_calls_and_deduplicated_citations()
-> Result<(), Box<dyn Error>> {
    let body = r#"{
        "choices": [{
            "message": {
                "role": "assistant",
                "content": null,
                "tool_calls": [
                    {"id":"call-1","type":"function","function":{"name":"read_file","arguments":"{\"path\":\"a.txt\"}"}},
                    {"id":"ds-1","type":"deepseek_web_search","function":{"name":"deepseek_web_search","arguments":"{}"}},
                    {"id":"ds-2","type":"deepseek_read_url","function":{"name":"read_url","arguments":"{}"}},
                    {"id":"call-2","type":"function","function":{"name":"deepseek_web_search","arguments":"{}"}},
                    {"id":"","type":"function","function":{"name":"no_id","arguments":"{}"}},
                    {"id":"call-3","type":"function","function":{"name":"","arguments":"{}"}},
                    {"id":"call-9","type":"function","function":null},
                    {"id":"call-4","type":"function","function":{"name":"bash","arguments":"not json"}},
                    {"id":"call-5","type":"function","function":{"name":"list_files"}}
                ],
                "annotations": [
                    {"type":"file_citation","file_citation":{"file_id":"f-1"}},
                    {"type":"url_citation","url":"https://example.com/a","title":"A"},
                    {"url":"https://example.com/b"},
                    {"type":"url_citation","url_citation":{"url":"https://example.com/a","title":"Duplicate"}},
                    {"type":"url_citation","url_citation":{"title":"Unlinked"}}
                ]
            },
            "finish_reason": "stop"
        }],
        "web_search": [
            {"title":"GLM","link":"https://bigmodel.cn/doc","content":"Excerpt"},
            {"title":"Unlinked","content":"no link"},
            {"link":"https://bigmodel.cn/doc","title":"Duplicate","content":"again"}
        ],
        "usage": {"prompt_tokens":12,"completion_tokens":3}
    }"#;
    let transport = ScriptedTransport::streaming(body);

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiCompatible),
        json_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::ToolCallStart {
                id: "call-1".to_owned(),
                name: "read_file".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"path":"a.txt"}"#.to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: call("call-1", "read_file", json!({ "path": "a.txt" })),
            },
            StreamEvent::ToolCallStart {
                id: "call-4".to_owned(),
                name: "bash".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: "not json".to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: ToolCall::from_raw_arguments("call-4", "bash", "not json", None),
            },
            StreamEvent::ToolCallStart {
                id: "call-5".to_owned(),
                name: "list_files".to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: ToolCall::from_raw_arguments("call-5", "list_files", "", None),
            },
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
                            title: "GLM".to_owned(),
                            url: "https://bigmodel.cn/doc".to_owned(),
                            snippet: "Excerpt".to_owned(),
                        },
                        WebSearchSource {
                            title: "A".to_owned(),
                            url: "https://example.com/a".to_owned(),
                            snippet: String::new(),
                        },
                        WebSearchSource {
                            title: "https://example.com/b".to_owned(),
                            url: "https://example.com/b".to_owned(),
                            snippet: String::new(),
                        },
                    ],
                },
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 12,
                    output: 3,
                }),
            ),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_chat_json_reports_the_finish_reason_of_a_choice_without_a_message()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(r#"{"choices":[{"finish_reason":"length"}]}"#);

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiCompatible),
        json_request(),
    )
    .await?;

    assert_eq!(events, [done(StopReason::Length, None)], "finish reason");

    let empty = ScriptedTransport::streaming(r#"{"choices":[]}"#);

    let result = collect(
        &empty,
        endpoint(ApiFormat::OpenAiCompatible),
        json_request(),
    )
    .await;

    let Err(error) = result else {
        return Err("a body without choices was accepted".into());
    };
    assert_classified(
        &error,
        &failure::failed_precondition(failed_precondition::Reason::EndpointMismatch, String::new()),
    );
    Ok(())
}

#[tokio::test]
async fn openai_chat_json_rejects_a_malformed_body_and_surfaces_an_error_object()
-> Result<(), Box<dyn Error>> {
    for (body, expected, prefix) in [
        (
            r#"{"choices":["#,
            failure::failed_precondition(
                failed_precondition::Reason::EndpointMismatch,
                String::new(),
            ),
            "bad completion json: ",
        ),
        (
            r#"{"error":{"message":"model not found"}}"#,
            failure::unavailable(unavailable::Reason::ProviderFailure, String::new()),
            "upstream error: ",
        ),
        (
            r#"{"error":{}}"#,
            failure::unavailable(unavailable::Reason::ProviderFailure, String::new()),
            "upstream error: ",
        ),
    ] {
        let transport = ScriptedTransport::streaming(body);

        let result = collect(
            &transport,
            endpoint(ApiFormat::OpenAiCompatible),
            json_request(),
        )
        .await;

        let Err(error) = result else {
            return Err(format!("accepted {body}").into());
        };
        assert_classified(&error, &expected);
        assert!(
            error.failure.detail.starts_with(prefix),
            "{body}: {}",
            error.failure.detail
        );
    }
    Ok(())
}

#[tokio::test]
async fn openai_chat_sends_empty_search_and_cache_option_objects_when_no_field_is_set()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("data: [DONE]\n\n");
    let request = ModelRequest {
        model: "m".to_owned(),
        messages: vec![user("Hi")],
        wire: ResolvedWireParams {
            stream: Some(true),
            builtin_web_search: Some(BuiltinWebSearchWire::Openai { context_size: None }),
            prompt_cache: Some(PromptCacheWire {
                mode: None,
                ttl: None,
            }),
            ..Default::default()
        },
        ..Default::default()
    };

    let events = collect(&transport, endpoint(ApiFormat::OpenAiCompatible), request).await?;

    let body = transport.sent()[0].body.clone().ok_or("missing body")?;
    assert_eq!(body["web_search_options"], json!({}), "web_search_options");
    assert_eq!(
        body["prompt_cache_options"],
        json!({}),
        "prompt_cache_options"
    );
    assert_eq!(events, [done(StopReason::Stop, None)], "events");
    Ok(())
}

#[tokio::test]
async fn openai_chat_replays_a_pending_tool_call_without_reasoning_when_the_turn_had_none()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("data: [DONE]\n\n");
    let request = ModelRequest {
        model: "m".to_owned(),
        messages: vec![
            user("Weather in Paris?"),
            assistant(
                vec![ContentBlock::ToolCall(call(
                    "call_1",
                    "get_weather",
                    json!({ "city": "Paris" }),
                ))],
                StopReason::ToolUse,
            ),
            tool_result("call_1", "get_weather", "Sunny", false),
        ],
        wire: ResolvedWireParams {
            stream: Some(true),
            ..Default::default()
        },
        ..Default::default()
    };

    collect(&transport, endpoint(ApiFormat::OpenAiCompatible), request).await?;

    let body = transport.sent()[0].body.clone().ok_or("missing body")?;
    assert_eq!(
        body["messages"],
        json!([
            { "role": "user", "content": "Weather in Paris?" },
            {
                "role": "assistant",
                "content": "",
                "tool_calls": [{
                    "id": "call_1",
                    "type": "function",
                    "function": { "name": "get_weather", "arguments": "{\"city\":\"Paris\"}" },
                }],
            },
            { "role": "tool", "tool_call_id": "call_1", "content": "Sunny" },
        ]),
        "messages"
    );
    Ok(())
}

#[tokio::test]
async fn openai_chat_stream_keeps_unique_citations_and_titles_unnamed_sources_with_their_url()
-> Result<(), Box<dyn Error>> {
    let sse = concat!(
        r#"data: {"choices":[{"delta":{"content":"Found.","annotations":["#,
        r#"{"type":"file_citation","file_citation":{"file_id":"f-1"}},"#,
        r#"{"type":"url_citation","url":"https://example.com/a","title":"A"},"#,
        r#"{"url":"https://example.com/b"},"#,
        r#"{"type":"url_citation","url_citation":{"url":"https://example.com/a","title":"Duplicate"}},"#,
        r#"{"type":"url_citation","url_citation":{"title":"Unlinked"}}"#,
        r#"]}}]}"#,
        "\n\n",
        r#"data: {"choices":[],"web_search":[{"title":"GLM","link":"https://bigmodel.cn/doc","content":"Excerpt"}]}"#,
        "\n\n",
        "data: [DONE]\n\n",
    );
    let transport = ScriptedTransport::streaming(sse);
    let request = ModelRequest {
        model: "m".to_owned(),
        messages: vec![user("Hi")],
        wire: ResolvedWireParams {
            stream: Some(true),
            ..Default::default()
        },
        ..Default::default()
    };

    let events = collect(&transport, endpoint(ApiFormat::OpenAiCompatible), request).await?;

    assert_eq!(
        events,
        [
            delta("Found."),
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
                            title: "A".to_owned(),
                            url: "https://example.com/a".to_owned(),
                            snippet: String::new(),
                        },
                        WebSearchSource {
                            title: "https://example.com/b".to_owned(),
                            url: "https://example.com/b".to_owned(),
                            snippet: String::new(),
                        },
                        WebSearchSource {
                            title: "GLM".to_owned(),
                            url: "https://bigmodel.cn/doc".to_owned(),
                            snippet: "Excerpt".to_owned(),
                        },
                    ],
                },
            },
            done(StopReason::Stop, None),
        ],
        "events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_chat_sse_concatenates_multiline_data_frames_and_bounds_tool_slots()
-> Result<(), Box<dyn Error>> {
    let multiline = concat!(
        ": comment\n",
        "data: {\n",
        "data:   \"choices\": [{\"delta\": {\"content\": \"multi\"}}]\n",
        "data: }\n\n",
        "data: [DONE]\n\n",
    );
    let transport = ScriptedTransport::streaming(multiline);
    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiCompatible),
        ask_streaming(),
    )
    .await?;
    assert_eq!(events, [delta("multi"), done(StopReason::Stop, None),]);

    let huge_sse: String = (0..129_u32)
        .map(|idx| {
            format!(
                "data: {{\"choices\":[{{\"delta\":{{\"tool_calls\":[{{\"index\":{},\"id\":\"c_{idx}\",\"function\":{{\"name\":\"bash\",\"arguments\":\"{{}}\"}}}}]}}}}]}}\n\n",
                idx.saturating_mul(1_000_000)
            )
        })
        .collect();
    let overflow = collect(
        &ScriptedTransport::streaming(&huge_sse),
        endpoint(ApiFormat::OpenAiCompatible),
        ask_streaming(),
    )
    .await;
    assert!(
        overflow
            .err()
            .is_some_and(|e| e.failure.detail.contains("exceed 128 per step")),
        "capped at 128 sparse tool indices without OOM"
    );
    Ok(())
}

fn ask_streaming() -> ModelRequest {
    ModelRequest {
        model: "m".to_owned(),
        messages: vec![user("Hi")],
        wire: ResolvedWireParams {
            stream: Some(true),
            ..Default::default()
        },
        ..Default::default()
    }
}
