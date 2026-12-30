//! OpenAI Chat Completions responses: single JSON bodies, citation
//! bookkeeping, and the option objects sent without their sub-fields.

mod common;

use std::collections::HashSet;
use std::error::Error;

use lemma_ai::{
    BuiltinWebSearchWire, ModelRequest, PromptCacheWire, ResolvedWireParams, StreamEvent,
};
use lemma_core::{
    ApiFormat, ContentBlock, Failure, FailureReason, ModelCapabilities, StopReason, ThinkingReplay,
    ToolCall, Usage, WebSearchContent, WebSearchSource,
};
use serde_json::json;

use crate::common::{
    ScriptedTransport, assert_classified, assistant, call, collect, collect_outcomes, delta, done,
    endpoint, text, thinking, tool_result, user,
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
        endpoint(ApiFormat::OpenAiChatCompletions),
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
                    ..Default::default()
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
        endpoint(ApiFormat::OpenAiChatCompletions),
        json_request(),
    )
    .await?;

    assert_eq!(events, [done(StopReason::Length, None)], "finish reason");

    let empty = ScriptedTransport::streaming(r#"{"choices":[]}"#);

    let result = collect(
        &empty,
        endpoint(ApiFormat::OpenAiChatCompletions),
        json_request(),
    )
    .await;

    let Err(error) = result else {
        return Err("a body without choices was accepted".into());
    };
    assert_classified(
        &error,
        &Failure::new(FailureReason::EndpointMismatch, String::new()),
    );
    Ok(())
}

#[tokio::test]
async fn openai_chat_json_rejects_a_malformed_body_and_surfaces_an_error_object()
-> Result<(), Box<dyn Error>> {
    for (body, expected, prefix) in [
        (
            r#"{"choices":["#,
            Failure::new(FailureReason::EndpointMismatch, String::new()),
            "bad completion json: ",
        ),
        (
            r#"{"error":{"message":"model not found"}}"#,
            Failure::new(FailureReason::ProviderFailure, String::new()),
            "upstream error: ",
        ),
        (
            r#"{"error":{}}"#,
            Failure::new(FailureReason::ProviderFailure, String::new()),
            "upstream error: ",
        ),
    ] {
        let transport = ScriptedTransport::streaming(body);

        let result = collect(
            &transport,
            endpoint(ApiFormat::OpenAiChatCompletions),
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

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiChatCompletions),
        request,
    )
    .await?;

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

    collect(
        &transport,
        endpoint(ApiFormat::OpenAiChatCompletions),
        request,
    )
    .await?;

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

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiChatCompletions),
        request,
    )
    .await?;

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
async fn openai_chat_sse_concatenates_multiline_data_frames() -> Result<(), Box<dyn Error>> {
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
        endpoint(ApiFormat::OpenAiChatCompletions),
        ask_streaming(),
    )
    .await?;
    assert_eq!(events, [delta("multi"), done(StopReason::Stop, None),]);
    Ok(())
}

/// The ids of the tool calls started and the calls ended, each in event order.
fn started_and_ended(events: &[StreamEvent]) -> (Vec<&str>, Vec<&ToolCall>) {
    let started = events.iter().filter_map(|event| match event {
        StreamEvent::ToolCallStart { id, .. } => Some(id.as_str()),
        _ => None,
    });
    let ended = events.iter().filter_map(|event| match event {
        StreamEvent::ToolCallEnd { call } => Some(call),
        _ => None,
    });
    (started.collect(), ended.collect())
}

#[tokio::test]
async fn openai_chat_streams_every_parallel_tool_call_in_order() -> Result<(), Box<dyn Error>> {
    let calls: String = (0..140_u32)
        .map(|index| {
            let chunk = json!({ "choices": [{ "delta": { "tool_calls": [{
                "index": index * 1_000_000,
                "id": format!("c{index}"),
                "function": { "name": "bash", "arguments": "{}" }
            }] } }] });
            format!("data: {chunk}\n\n")
        })
        .collect();

    let events = collect(
        &ScriptedTransport::streaming(&format!("{calls}data: [DONE]\n\n")),
        endpoint(ApiFormat::OpenAiChatCompletions),
        ask_streaming(),
    )
    .await?;

    let expected: Vec<String> = (0..140).map(|index| format!("c{index}")).collect();
    let (started, ended) = started_and_ended(&events);
    let ended: Vec<&str> = ended.iter().map(|call| call.id.as_str()).collect();
    assert_eq!(started, expected);
    assert_eq!(ended, expected);
    assert_eq!(events.last(), Some(&done(StopReason::ToolUse, None)));
    Ok(())
}

#[tokio::test]
async fn openai_chat_keeps_tool_calls_streamed_without_an_index_apart() -> Result<(), Box<dyn Error>>
{
    let fragments = [
        json!({ "index": 0, "id": "c0", "function": { "name": "bash", "arguments": "{}" } }),
        json!({ "id": "c1", "function": { "name": "read_file", "arguments": "{\"path\":" } }),
        json!({ "function": { "arguments": "\"a\"" } }),
        json!({ "id": "", "function": { "arguments": "}" } }),
        json!({ "id": "c2", "function": { "name": "read_file", "arguments": "{\"path\":" } }),
        json!({ "id": "c2", "function": { "arguments": "\"b\"}" } }),
    ];
    let sse: String = fragments
        .iter()
        .map(|call| json!({ "choices": [{ "delta": { "tool_calls": [call] } }] }))
        .map(|chunk| format!("data: {chunk}\n\n"))
        .collect();

    let events = collect(
        &ScriptedTransport::streaming(&format!("{sse}data: [DONE]\n\n")),
        endpoint(ApiFormat::OpenAiChatCompletions),
        ask_streaming(),
    )
    .await?;

    let (started, ended) = started_and_ended(&events);
    assert_eq!(started, ["c0", "c1", "c2"]);
    assert_eq!(
        ended,
        [
            &call("c0", "bash", json!({})),
            &call("c1", "read_file", json!({ "path": "a" })),
            &call("c2", "read_file", json!({ "path": "b" })),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn openai_chat_joins_the_fragments_of_a_call_without_index_and_id()
-> Result<(), Box<dyn Error>> {
    let sse = concat!(
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"function\":{\"name\":\"bash\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"function\":{\"arguments\":\"{}\"}}]}}]}\n\n",
        "data: [DONE]\n\n",
    );

    let events = collect(
        &ScriptedTransport::streaming(sse),
        endpoint(ApiFormat::OpenAiChatCompletions),
        ask_streaming(),
    )
    .await?;

    let (started, ended) = started_and_ended(&events);
    let [id] = started[..] else {
        return Err(format!("expected one call: {events:?}").into());
    };
    assert_eq!(ended, [&call(id, "bash", json!({}))]);
    assert_eq!(events.last(), Some(&done(StopReason::ToolUse, None)));
    Ok(())
}

#[tokio::test]
async fn openai_chat_reads_null_lists_like_absent_ones() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(concat!(
        "data: {\"choices\":null,\"web_search\":null}\n\n",
        "data: {\"choices\":[{\"delta\":{\"content\":\"Hi\",\"tool_calls\":null,",
        "\"annotations\":null},\"finish_reason\":null}],\"usage\":null}\n\n",
        "data: [DONE]\n\n",
    ));

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiChatCompletions),
        ask_streaming(),
    )
    .await?;

    assert_eq!(events, [delta("Hi"), done(StopReason::Stop, None)]);
    Ok(())
}

#[tokio::test]
async fn openai_chat_reads_the_usage_shapes_of_compatible_vendors() -> Result<(), Box<dyn Error>> {
    let detailed = Usage {
        input: 100,
        output: 30,
        cache_read: Some(64),
        cache_write: Some(8),
        reasoning: Some(12),
    };
    for (vendor, chunk, usage) in [
        (
            "OpenAI",
            r#"{"choices":[],"usage":{"prompt_tokens":100,"completion_tokens":30,"prompt_tokens_details":{"cached_tokens":64,"cache_creation_input_tokens":8},"completion_tokens_details":{"reasoning_tokens":12}}}"#,
            detailed,
        ),
        (
            "DeepSeek",
            r#"{"choices":[],"usage":{"prompt_tokens":100,"completion_tokens":30,"prompt_cache_hit_tokens":64,"prompt_cache_miss_tokens":36,"completion_tokens_details":{"reasoning_tokens":12}}}"#,
            Usage {
                cache_write: None,
                ..detailed
            },
        ),
        (
            "Kimi",
            r#"{"choices":[{"delta":{},"finish_reason":"stop","usage":{"prompt_tokens":100,"completion_tokens":30}}]}"#,
            Usage {
                input: 100,
                output: 30,
                ..Usage::default()
            },
        ),
        (
            "negative sentinels",
            r#"{"choices":[],"usage":{"prompt_tokens":-1,"completion_tokens":-1,"prompt_tokens_details":{"cached_tokens":-1,"cache_creation_input_tokens":-1},"completion_tokens_details":{"reasoning_tokens":-1}}}"#,
            Usage::default(),
        ),
        (
            "both places",
            r#"{"choices":[{"delta":{},"usage":{"prompt_tokens":1,"completion_tokens":1}}],"usage":{"prompt_tokens":100,"completion_tokens":30}}"#,
            Usage {
                input: 100,
                output: 30,
                ..Usage::default()
            },
        ),
    ] {
        let transport = ScriptedTransport::streaming(&format!("data: {chunk}\n\ndata: [DONE]\n\n"));

        let events = collect(
            &transport,
            endpoint(ApiFormat::OpenAiChatCompletions),
            ask_streaming(),
        )
        .await?;

        assert_eq!(events, [done(StopReason::Stop, Some(usage))], "{vendor}");
    }
    Ok(())
}

#[tokio::test]
async fn openai_chat_sends_reasoning_on_every_reply_to_a_model_that_requires_it()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming("data: [DONE]\n\n");
    let signed = ThinkingReplay::Anthropic {
        signature: "sig".to_owned(),
    };
    let request = ModelRequest {
        messages: vec![
            user("Hi"),
            assistant(
                vec![ContentBlock::ToolCall(call("c1", "bash", json!({})))],
                StopReason::ToolUse,
            ),
            tool_result("c1", "bash", "ok", false),
            assistant(
                vec![thinking("plan", Some(signed)), text("Done.")],
                StopReason::Stop,
            ),
            assistant(vec![text("Anything else?")], StopReason::Stop),
            user("No"),
        ],
        capabilities: ModelCapabilities {
            always_replay_reasoning: true,
            ..Default::default()
        },
        ..ask_streaming()
    };

    collect(
        &transport,
        endpoint(ApiFormat::OpenAiChatCompletions),
        request,
    )
    .await?;

    let body = transport.sent()[0].body.clone().ok_or("missing body")?;
    let sent: Vec<_> = body["messages"]
        .as_array()
        .ok_or("no messages")?
        .iter()
        .map(|message| message.get("reasoning_content").and_then(|r| r.as_str()))
        .collect();
    assert_eq!(
        sent,
        [None, Some(""), None, Some("plan"), Some(""), None],
        "only assistant messages carry reasoning, empty when they have none"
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

/// Asserts that `events` hold exactly the calls `bash` and `read_file`, each complete under an
/// id synthesized for `step` and its slot, and end with a tool use stop.
fn assert_synthesized_calls(events: &[StreamEvent], step: u32) -> Result<(), Box<dyn Error>> {
    let (started, _) = started_and_ended(events);
    let [first, second] = started[..] else {
        return Err(format!("expected two calls: {events:?}").into());
    };
    for (slot, id) in [first, second].into_iter().enumerate() {
        let suffix = id
            .strip_prefix(&format!("call_{step}_{slot}_"))
            .ok_or_else(|| format!("unexpected id {id}"))?;
        assert_eq!(suffix.len(), 8, "suffix of {id}");
        assert!(
            suffix.chars().all(|digit| digit.is_ascii_hexdigit()),
            "suffix of {id}"
        );
    }
    assert_eq!(
        events,
        [
            StreamEvent::ToolCallStart {
                id: first.to_owned(),
                name: "bash".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"command":"ls"}"#.to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: call(first, "bash", json!({ "command": "ls" })),
            },
            StreamEvent::ToolCallStart {
                id: second.to_owned(),
                name: "read_file".to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: ToolCall::from_raw_arguments(second, "read_file", "", None),
            },
            done(StopReason::ToolUse, None),
        ],
        "events of the calls without an id"
    );
    Ok(())
}

#[tokio::test]
async fn openai_chat_gives_each_streamed_call_without_an_id_a_unique_one()
-> Result<(), Box<dyn Error>> {
    let calls = concat!(
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[",
        "{\"index\":0,\"id\":\"\",\"function\":{\"name\":\"bash\",\"arguments\":\"{\\\"command\\\":\"}},",
        "{\"index\":1,\"function\":{\"name\":\"read_file\"}}]}}]}\n\n",
        "data: {\"choices\":[{\"delta\":{\"tool_calls\":[",
        "{\"index\":0,\"function\":{\"name\":\"\",\"arguments\":\"\\\"ls\\\"}\"}}]}}]}\n\n",
    );
    let endings = [
        "data: {\"choices\":[{\"finish_reason\":\"tool_calls\"}]}\n\ndata: [DONE]\n\n",
        "data: [DONE]\n\n",
        "data: {\"choices\":[{\"finish_reason\":\"stop\"}]}\n\n",
    ];
    let mut seen = HashSet::new();
    for ending in endings {
        let request = ModelRequest {
            step: 3,
            ..ask_streaming()
        };

        let events = collect(
            &ScriptedTransport::streaming(&format!("{calls}{ending}")),
            endpoint(ApiFormat::OpenAiChatCompletions),
            request,
        )
        .await?;

        assert_synthesized_calls(&events, 3)?;
        for id in started_and_ended(&events).0 {
            assert!(seen.insert(id.to_owned()), "{id} repeats");
        }
    }
    Ok(())
}

#[tokio::test]
async fn openai_chat_json_gives_each_call_without_an_id_a_unique_one() -> Result<(), Box<dyn Error>>
{
    let body = r#"{"choices":[{"message":{"tool_calls":[
        {"id":"","type":"function","function":{"name":"bash","arguments":"{\"command\":\"ls\"}"}},
        {"type":"function","function":{"name":"read_file"}}
    ]}}]}"#;

    let events = collect(
        &ScriptedTransport::streaming(body),
        endpoint(ApiFormat::OpenAiChatCompletions),
        ModelRequest {
            step: 2,
            ..json_request()
        },
    )
    .await?;

    assert_synthesized_calls(&events, 2)
}

#[tokio::test]
async fn openai_chat_rejects_a_call_without_a_name() -> Result<(), Box<dyn Error>> {
    let unnamed = "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"\",\"arguments\":\"{}\"}}]}}]}\n\n";
    let bodies = [
        format!("{unnamed}data: {{\"choices\":[{{\"finish_reason\":\"tool_calls\"}}]}}\n\n"),
        format!("{unnamed}data: [DONE]\n\n"),
        format!("{unnamed}data: {{\"choices\":[{{\"finish_reason\":\"stop\"}}]}}\n\n"),
    ];
    for body in bodies {
        let error = collect(
            &ScriptedTransport::streaming(&body),
            endpoint(ApiFormat::OpenAiChatCompletions),
            ask_streaming(),
        )
        .await
        .err()
        .ok_or_else(|| format!("accepted {body}"))?;

        assert_classified(
            &error,
            &Failure::new(FailureReason::EndpointMismatch, String::new()),
        );
    }

    let error = collect(
        &ScriptedTransport::streaming(
            r#"{"choices":[{"message":{"tool_calls":[{"id":"c1","type":"function","function":null}]}}]}"#,
        ),
        endpoint(ApiFormat::OpenAiChatCompletions),
        json_request(),
    )
    .await
    .err()
    .ok_or("accepted a JSON call without a name")?;
    assert_classified(
        &error,
        &Failure::new(FailureReason::EndpointMismatch, String::new()),
    );
    Ok(())
}

#[tokio::test]
async fn openai_chat_reports_a_stream_cut_inside_a_call_as_interrupted()
-> Result<(), Box<dyn Error>> {
    let fragments = [
        json!({ "index": 0, "id": "c1", "function": { "name": "bash", "arguments": "{}" } }),
        json!({ "index": 1, "function": { "name": "bash", "arguments": "{" } }),
        json!({ "index": 2, "id": "c3" }),
    ];
    let sse: String = fragments
        .iter()
        .map(|call| json!({ "choices": [{ "delta": { "tool_calls": [call] } }] }))
        .map(|chunk| format!("data: {chunk}\n\n"))
        .collect();

    let mut outcomes = collect_outcomes(
        &ScriptedTransport::streaming(&sse),
        endpoint(ApiFormat::OpenAiChatCompletions),
        ask_streaming(),
    )
    .await?;

    let Some(Err(error)) = outcomes.pop() else {
        return Err("a stream without a terminal event ended normally".into());
    };
    assert_classified(
        &error,
        &Failure::new(FailureReason::ReplyInterrupted, String::new()),
    );
    let events: Vec<StreamEvent> = outcomes.into_iter().collect::<Result<_, _>>()?;
    let (started, ended) = started_and_ended(&events);
    assert_eq!(started, ["c1"]);
    assert_eq!(ended, [&call("c1", "bash", json!({}))]);
    Ok(())
}

#[tokio::test]
async fn openai_chat_drops_every_fragment_of_a_call_deepseek_runs() -> Result<(), Box<dyn Error>> {
    let fragments = [
        json!({ "index": 0, "id": "ds-1", "type": "deepseek_web_search", "function": { "name": "deepseek_web_search", "arguments": "" } }),
        json!({ "index": 0, "function": { "arguments": "{\"query\":\"rust\"}" } }),
    ];
    let sse: String = fragments
        .iter()
        .map(|call| json!({ "choices": [{ "delta": { "tool_calls": [call] } }] }))
        .map(|chunk| format!("data: {chunk}\n\n"))
        .collect();

    let events = collect(
        &ScriptedTransport::streaming(&format!("{sse}data: [DONE]\n\n")),
        endpoint(ApiFormat::OpenAiChatCompletions),
        ask_streaming(),
    )
    .await?;

    assert_eq!(events, [done(StopReason::Stop, None)]);
    Ok(())
}
