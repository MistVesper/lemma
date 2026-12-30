//! OpenAI Responses history encoding, wire option omissions, single JSON bodies, and stream events for partial or unindexed vendor items.

mod common;

use std::error::Error;

use lemma_ai::{
    BuiltinWebSearchWire, ModelRequest, PromptCacheWire, ResolvedWireParams, StreamEvent,
};
use lemma_core::{
    ApiFormat, ContentBlock, Failure, FailureReason, StopReason, ThinkingReplay, ToolCall,
    ToolCallReplay, Usage, WebSearchContent, WebSearchSource,
};
use serde_json::json;

use crate::common::{
    ScriptedTransport, assert_classified, assistant, collect, collect_outcomes, delta, done,
    endpoint, text, thinking, tool_result, user,
};

fn sse(lines: &[&str]) -> String {
    lines
        .iter()
        .map(|line| format!("data: {line}\n\n"))
        .collect()
}

fn streaming_request() -> ModelRequest {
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

fn json_request() -> ModelRequest {
    ModelRequest {
        model: "m".to_owned(),
        messages: vec![user("Hi")],
        ..Default::default()
    }
}

fn signed_call(id: &str, item_id: &str) -> ToolCall {
    let replay = ToolCallReplay::OpenAiResponses {
        item_id: item_id.to_owned(),
    };
    ToolCall::from_value(id, "read_file", json!({ "path": "a.txt" }), Some(replay))
}

#[tokio::test]
async fn openai_responses_sends_reasoning_only_with_encrypted_content_and_item_ids_only_beside_it()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.completed","response":{"status":"completed"}}"#,
    ]));
    let req = ModelRequest {
        model: "gpt-5".to_owned(),
        messages: vec![
            user("Hi"),
            assistant(
                vec![
                    thinking(
                        "",
                        Some(ThinkingReplay::OpenAiResponses {
                            id: String::new(),
                            encrypted_content: Some("enc_1".to_owned()),
                        }),
                    ),
                    thinking(
                        "plan",
                        Some(ThinkingReplay::OpenAiResponses {
                            id: "rs_1".to_owned(),
                            encrypted_content: None,
                        }),
                    ),
                    text(""),
                    ContentBlock::ToolCall(signed_call("call-1", "fc_1")),
                    ContentBlock::WebSearch(WebSearchContent {
                        id: "ws_1".to_owned(),
                        query: "rust async".to_owned(),
                        sources: Vec::new(),
                    }),
                ],
                StopReason::ToolUse,
            ),
            tool_result("call-1", "read_file", "hello", false),
            assistant(
                vec![
                    thinking(
                        "lost",
                        Some(ThinkingReplay::OpenAiResponses {
                            id: "rs_2".to_owned(),
                            encrypted_content: Some(String::new()),
                        }),
                    ),
                    ContentBlock::ToolCall(signed_call("call-2", "fc_2")),
                ],
                StopReason::ToolUse,
            ),
            tool_result("call-2", "read_file", "again", false),
        ],
        wire: ResolvedWireParams {
            stream: Some(true),
            ..Default::default()
        },
        ..Default::default()
    };

    collect(&transport, endpoint(ApiFormat::OpenAiResponses), req).await?;

    let body = transport.sent()[0].body.clone().ok_or("missing body")?;
    assert_eq!(
        body["input"],
        json!([
            { "role": "user", "content": "Hi" },
            { "type": "reasoning", "summary": [], "encrypted_content": "enc_1" },
            {
                "type": "function_call",
                "id": "fc_1",
                "call_id": "call-1",
                "name": "read_file",
                "arguments": r#"{"path":"a.txt"}"#,
            },
            { "type": "function_call_output", "call_id": "call-1", "output": "hello" },
            {
                "type": "function_call",
                "call_id": "call-2",
                "name": "read_file",
                "arguments": r#"{"path":"a.txt"}"#,
            },
            { "type": "function_call_output", "call_id": "call-2", "output": "again" },
        ]),
        "responses input items"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_reports_cached_and_reasoning_tokens() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.completed","response":{"status":"completed","usage":{"input_tokens":100,"input_tokens_details":{"cached_tokens":64},"output_tokens":30,"output_tokens_details":{"reasoning_tokens":12}}}}"#,
    ]));

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    let usage = Usage {
        input: 100,
        output: 30,
        cache_read: Some(64),
        cache_write: None,
        reasoning: Some(12),
    };
    assert_eq!(events, [done(StopReason::Stop, Some(usage))]);
    Ok(())
}

#[tokio::test]
async fn openai_responses_omits_unset_web_search_context_and_prompt_cache_fields()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.completed","response":{"status":"completed"}}"#,
    ]));
    let mode_only = ModelRequest {
        wire: ResolvedWireParams {
            stream: Some(true),
            builtin_web_search: Some(BuiltinWebSearchWire::Openai { context_size: None }),
            prompt_cache: Some(PromptCacheWire {
                mode: Some("implicit".to_owned()),
                ttl: None,
            }),
            ..Default::default()
        },
        ..streaming_request()
    };
    let ttl_only = ModelRequest {
        wire: ResolvedWireParams {
            stream: Some(true),
            prompt_cache: Some(PromptCacheWire {
                mode: None,
                ttl: Some("30m".to_owned()),
            }),
            ..Default::default()
        },
        ..streaming_request()
    };

    collect(&transport, endpoint(ApiFormat::OpenAiResponses), mode_only).await?;
    collect(&transport, endpoint(ApiFormat::OpenAiResponses), ttl_only).await?;

    let sent = transport.sent();
    let mode_body = sent[0].body.clone().ok_or("missing body")?;
    let ttl_body = sent[1].body.clone().ok_or("missing body")?;
    assert_eq!(
        mode_body["tools"],
        json!([{ "type": "web_search" }]),
        "web search tool without a context size"
    );
    assert_eq!(
        mode_body["prompt_cache_options"],
        json!({ "mode": "implicit" }),
        "prompt cache mode without a ttl"
    );
    assert_eq!(
        ttl_body["prompt_cache_options"],
        json!({ "ttl": "30m" }),
        "prompt cache ttl without a mode"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_rejects_a_malformed_or_failed_json_response() -> Result<(), Box<dyn Error>>
{
    let malformed = ScriptedTransport::streaming("{not json");

    let malformed_result = collect(
        &malformed,
        endpoint(ApiFormat::OpenAiResponses),
        json_request(),
    )
    .await;

    let Err(error) = malformed_result else {
        return Err("accepted a malformed json body".into());
    };
    assert_classified(
        &error,
        &Failure::new(FailureReason::EndpointMismatch, String::new()),
    );
    assert!(
        error.failure.detail.starts_with("bad responses json: "),
        "malformed json body: {}",
        error.failure.detail
    );

    let failed =
        ScriptedTransport::streaming(r#"{"status":"failed","error":{"message":"quota exceeded"}}"#);

    let failed_result = collect(
        &failed,
        endpoint(ApiFormat::OpenAiResponses),
        json_request(),
    )
    .await;

    let Err(error) = failed_result else {
        return Err("accepted a failed json body".into());
    };
    assert_classified(
        &error,
        &Failure::new(FailureReason::ProviderFailure, String::new()),
    );
    assert!(
        error.failure.detail.contains("quota exceeded"),
        "failed json body: {}",
        error.failure.detail
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_reads_refusals_and_skips_empty_and_unknown_json_output_items()
-> Result<(), Box<dyn Error>> {
    let body = r#"{
        "status": "completed",
        "output": [
            {"type":"message","content":[
                {"type":"refusal","refusal":"I can't help with that."},
                {"type":"output_text","text":""}
            ]},
            {"type":"message","content":[{"type":"output_text","text":""}]},
            {"type":"file_search_call","id":"fs_1","status":"completed"},
            {"type":"message","content":[{"type":"output_text","text":"Hello."}]}
        ],
        "usage": {"input_tokens":5,"output_tokens":3}
    }"#;
    let transport = ScriptedTransport::streaming(body);

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        json_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::TextStart,
            delta("I can't help with that."),
            StreamEvent::TextEnd,
            StreamEvent::TextStart,
            delta("Hello."),
            StreamEvent::TextEnd,
            done(
                StopReason::Stop,
                Some(Usage {
                    input: 5,
                    output: 3,
                    ..Default::default()
                })
            ),
        ],
        "json response events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_reports_length_for_an_incomplete_json_response()
-> Result<(), Box<dyn Error>> {
    let body = r#"{
        "status": "incomplete",
        "incomplete_details": {"reason": "max_output_tokens"},
        "output": [{"type":"message","content":[{"type":"output_text","text":"Partial"}]}],
        "usage": {"input_tokens":7,"output_tokens":2}
    }"#;
    let transport = ScriptedTransport::streaming(body);

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        json_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::TextStart,
            delta("Partial"),
            StreamEvent::TextEnd,
            done(
                StopReason::Length,
                Some(Usage {
                    input: 7,
                    output: 2,
                    ..Default::default()
                })
            ),
        ],
        "incomplete json response events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_pairs_function_call_events_by_item_id_without_output_index()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.output_item.added","item":{"type":"function_call","id":"fc_1","call_id":"call_1","name":"read_file","arguments":""}}"#,
        r#"{"type":"response.function_call_arguments.delta","item_id":"fc_1","delta":"{\"path\":"}"#,
        r#"{"type":"response.function_call_arguments.delta","item_id":"fc_1","delta":""}"#,
        r#"{"type":"response.function_call_arguments.delta","item_id":"fc_1","delta":"\"a.txt\"}"}"#,
        r#"{"type":"response.output_item.done","item":{"type":"function_call","id":"fc_1","call_id":"call_1","name":"read_file","arguments":"{\"path\":\"a.txt\"}"}}"#,
        r#"{"type":"response.completed","response":{"status":"completed","usage":{"input_tokens":9,"output_tokens":4}}}"#,
    ]));

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::ToolCallStart {
                id: "call_1".to_owned(),
                name: "read_file".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"path":"#.to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: r#""a.txt"}"#.to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: ToolCall::from_value(
                    "call_1",
                    "read_file",
                    json!({ "path": "a.txt" }),
                    Some(ToolCallReplay::OpenAiResponses {
                        item_id: "fc_1".to_owned(),
                    }),
                ),
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 9,
                    output: 4,
                    ..Default::default()
                })
            ),
        ],
        "unindexed function call events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_waits_for_the_call_id_and_name_before_emitting_a_tool_call()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.output_item.added","output_index":0,"item":{"type":"function_call","id":"fc_1","name":"read_file","arguments":"{\"path\":\"a.txt\"}"}}"#,
        r#"{"type":"response.output_item.done","output_index":0,"item":{"type":"function_call","id":"fc_1","call_id":"call_1","name":"read_file","arguments":"{\"path\":\"a.txt\"}"}}"#,
        r#"{"type":"response.output_item.added","output_index":1,"item":{"type":"function_call","id":"fc_2","call_id":"call_2","name":"bash","arguments":"{\"cmd\":\"ls\"}"}}"#,
        r#"{"type":"response.output_item.done","output_index":1,"item":{"type":"function_call","id":"fc_2","call_id":"call_2","name":"bash","arguments":"{\"cmd\":\"ls\"}"}}"#,
        r#"{"type":"response.function_call_arguments.delta","output_index":2,"item_id":"fc_3","delta":"{}"}"#,
        r#"{"type":"response.output_item.done","output_index":2,"item":{"type":"function_call","call_id":"call_3","name":"bash"}}"#,
        r#"{"type":"response.completed","response":{"status":"completed","usage":{"input_tokens":11,"output_tokens":6}}}"#,
    ]));

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::ToolCallStart {
                id: "call_1".to_owned(),
                name: "read_file".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"path":"a.txt"}"#.to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: ToolCall::from_value(
                    "call_1",
                    "read_file",
                    json!({ "path": "a.txt" }),
                    Some(ToolCallReplay::OpenAiResponses {
                        item_id: "fc_1".to_owned(),
                    }),
                ),
            },
            StreamEvent::ToolCallStart {
                id: "call_2".to_owned(),
                name: "bash".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"cmd":"ls"}"#.to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: ToolCall::from_value(
                    "call_2",
                    "bash",
                    json!({ "cmd": "ls" }),
                    Some(ToolCallReplay::OpenAiResponses {
                        item_id: "fc_2".to_owned(),
                    }),
                ),
            },
            StreamEvent::ToolCallStart {
                id: "call_3".to_owned(),
                name: "bash".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: "{}".to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: ToolCall::from_value("call_3", "bash", json!({}), None),
            },
            done(
                StopReason::ToolUse,
                Some(Usage {
                    input: 11,
                    output: 6,
                    ..Default::default()
                })
            ),
        ],
        "partial function call items"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_closes_a_pending_tool_call_when_the_stream_ends()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.output_item.added","output_index":0,"item":{"type":"function_call","id":"fc_1","call_id":"call_1","name":"read_file","arguments":""}}"#,
        r#"{"type":"response.function_call_arguments.delta","output_index":0,"item_id":"fc_1","delta":"{\"path\":\"a.txt\"}"}"#,
        "[DONE]",
    ]));

    let mut outcomes = collect_outcomes(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    let Some(Err(error)) = outcomes.pop() else {
        return Err("a stream without a terminal event ended normally".into());
    };
    assert_eq!(
        outcomes,
        [
            Ok(StreamEvent::ToolCallStart {
                id: "call_1".to_owned(),
                name: "read_file".to_owned(),
            }),
            Ok(StreamEvent::ToolCallDelta {
                delta: r#"{"path":"a.txt"}"#.to_owned(),
            }),
            Ok(StreamEvent::ToolCallEnd {
                call: ToolCall::from_value(
                    "call_1",
                    "read_file",
                    json!({ "path": "a.txt" }),
                    Some(ToolCallReplay::OpenAiResponses {
                        item_id: "fc_1".to_owned(),
                    }),
                ),
            }),
        ],
        "tool call closed before the failure"
    );
    assert_classified(
        &error,
        &Failure::new(FailureReason::ReplyInterrupted, String::new()),
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_ignores_message_items_and_reasoning_without_a_summary()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.output_item.added","output_index":0,"item":{"type":"reasoning","id":"rs_1","summary":[]}}"#,
        r#"{"type":"response.output_item.done","output_index":0,"item":{"type":"reasoning","id":"rs_1","summary":[]}}"#,
        r#"{"type":"response.output_item.added","output_index":1,"item":{"type":"message","id":"msg_1","role":"assistant","content":[]}}"#,
        r#"{"type":"response.output_text.delta","output_index":1,"item_id":"msg_1","delta":"Hello."}"#,
        r#"{"type":"response.output_item.done","output_index":1,"item":{"type":"message","id":"msg_1","role":"assistant","content":[{"type":"output_text","text":"Hello.","annotations":[]}]}}"#,
        r#"{"type":"response.completed","response":{"status":"completed"}}"#,
    ]));

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingEnd {
                replay: Some(ThinkingReplay::OpenAiResponses {
                    id: "rs_1".to_owned(),
                    encrypted_content: None,
                }),
            },
            delta("Hello."),
            done(StopReason::Stop, None),
        ],
        "message items and empty reasoning"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_ends_a_stream_whose_terminal_event_has_no_response()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[r#"{"type":"response.completed"}"#]));

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    assert_eq!(
        events,
        [done(StopReason::Stop, None)],
        "terminal event without a response snapshot"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_reports_stream_errors_from_either_payload_shape()
-> Result<(), Box<dyn Error>> {
    for payload in [
        r#"{"type":"error","error":{"message":"rate limit reached"}}"#,
        r#"{"type":"error","message":"stream disconnected"}"#,
    ] {
        let transport = ScriptedTransport::streaming(&sse(&[payload]));

        let result = collect(
            &transport,
            endpoint(ApiFormat::OpenAiResponses),
            streaming_request(),
        )
        .await;

        let Err(error) = result else {
            return Err(format!("accepted {payload}").into());
        };
        assert_classified(
            &error,
            &Failure::new(FailureReason::ProviderFailure, String::new()),
        );
        assert!(
            error.failure.detail.contains(payload),
            "{payload}: {}",
            error.failure.detail
        );
    }
    Ok(())
}

#[tokio::test]
async fn openai_responses_attaches_annotations_to_the_search_without_sources()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.output_item.added","output_index":0,"item":{"type":"web_search_call","id":"ws_1","action":{"query":"rust async"}}}"#,
        r#"{"type":"response.output_item.done","output_index":0,"item":{"type":"web_search_call","id":"ws_1"}}"#,
        r#"{"type":"response.output_text.annotation.added","output_index":1,"item_id":"msg_1","annotation":{"type":"url_citation","url":"https://doc.rust-lang.org","title":"Rust Docs"}}"#,
        r#"{"type":"response.output_text.annotation.added","output_index":1,"item_id":"msg_1","annotation":{"type":"url_citation","url":"https://example.com"}}"#,
        r#"{"type":"response.output_text.annotation.added","output_index":1,"item_id":"msg_1","annotation":{"type":"url_citation","url":"https://doc.rust-lang.org","title":"Rust Docs"}}"#,
        r#"{"type":"response.output_text.annotation.added","output_index":1,"item_id":"msg_1","annotation":{"type":"file_citation","file_id":"file_1"}}"#,
        r#"{"type":"response.output_text.annotation.added","output_index":1,"item_id":"msg_1","annotation":{"type":"url_citation","title":"Unlinked"}}"#,
        r#"{"type":"response.output_text.delta","output_index":1,"item_id":"msg_1","delta":"See docs."}"#,
        r#"{"type":"response.completed","response":{"status":"completed","output":[{"type":"message","id":"msg_1","content":[{"type":"output_text","text":"See docs.","annotations":[{"type":"url_citation","url":"https://doc.rust-lang.org","title":"Rust Docs"},{"type":"url_citation","url":"https://blog.rust-lang.org","title":"Rust Blog"}]}]}],"usage":{"input_tokens":12,"output_tokens":5}}}"#,
    ]));

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::WebSearchStart {
                id: "ws_1".to_owned(),
                query: "rust async".to_owned(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "ws_1".to_owned(),
                    query: "rust async".to_owned(),
                    sources: Vec::new(),
                },
            },
            delta("See docs."),
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "ws_1".to_owned(),
                    query: "rust async".to_owned(),
                    sources: vec![
                        WebSearchSource {
                            title: "Rust Docs".to_owned(),
                            url: "https://doc.rust-lang.org".to_owned(),
                            snippet: String::new(),
                        },
                        WebSearchSource {
                            title: "https://example.com".to_owned(),
                            url: "https://example.com".to_owned(),
                            snippet: String::new(),
                        },
                        WebSearchSource {
                            title: "Rust Blog".to_owned(),
                            url: "https://blog.rust-lang.org".to_owned(),
                            snippet: String::new(),
                        },
                    ],
                },
            },
            done(
                StopReason::Stop,
                Some(Usage {
                    input: 12,
                    output: 5,
                    ..Default::default()
                })
            ),
        ],
        "citations attached to the search without sources"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_synthesizes_a_search_for_citations_without_a_search_call()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.output_text.annotation.added","output_index":0,"item_id":"msg_1","annotation":{"type":"url_citation","url":"https://openai.com/docs","title":"OpenAI Docs"}}"#,
        r#"{"type":"response.output_text.delta","output_index":0,"item_id":"msg_1","delta":"Per the docs."}"#,
        r#"{"type":"response.completed","response":{"status":"completed"}}"#,
    ]));

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            delta("Per the docs."),
            StreamEvent::WebSearchStart {
                id: "ws_0".to_owned(),
                query: String::new(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "ws_0".to_owned(),
                    query: String::new(),
                    sources: vec![WebSearchSource {
                        title: "OpenAI Docs".to_owned(),
                        url: "https://openai.com/docs".to_owned(),
                        snippet: String::new(),
                    }],
                },
            },
            done(StopReason::Stop, None),
        ],
        "synthesized citation search"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_ends_a_search_that_never_completes() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.output_item.added","output_index":0,"item":{"type":"web_search_call","id":"ws_1","action":{"query":"rust async"}}}"#,
        "[DONE]",
    ]));

    let mut outcomes = collect_outcomes(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    let Some(Err(error)) = outcomes.pop() else {
        return Err("a stream without a terminal event ended normally".into());
    };
    assert_eq!(
        outcomes,
        [
            Ok(StreamEvent::WebSearchStart {
                id: "ws_1".to_owned(),
                query: "rust async".to_owned(),
            }),
            Ok(StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "ws_1".to_owned(),
                    query: "rust async".to_owned(),
                    sources: Vec::new(),
                },
            }),
        ],
        "search closed before the failure"
    );
    assert_classified(
        &error,
        &Failure::new(FailureReason::ReplyInterrupted, String::new()),
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_names_unidentified_searches_and_filters_their_sources()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.output_item.added","output_index":0,"item":{"type":"web_search_call","action":{"type":"open_page","url":"https://openai.com/responses"}}}"#,
        r#"{"type":"response.output_item.done","output_index":0,"item":{"type":"web_search_call","action":{"type":"open_page","url":"https://openai.com/responses","sources":[{"url":"https://openai.com/responses","title":"Responses API"},{"url":"https://openai.com/responses"},{"title":"Unlinked"},{"url":"https://platform.openai.com"}]}}}"#,
        r#"{"type":"response.completed","response":{"status":"completed"}}"#,
    ]));

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::WebSearchStart {
                id: "ws_0".to_owned(),
                query: "https://openai.com/responses".to_owned(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "ws_0".to_owned(),
                    query: "https://openai.com/responses".to_owned(),
                    sources: vec![
                        WebSearchSource {
                            title: "Responses API".to_owned(),
                            url: "https://openai.com/responses".to_owned(),
                            snippet: String::new(),
                        },
                        WebSearchSource {
                            title: "https://platform.openai.com".to_owned(),
                            url: "https://platform.openai.com".to_owned(),
                            snippet: String::new(),
                        },
                    ],
                },
            },
            done(StopReason::Stop, None),
        ],
        "unidentified search events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_ignores_a_repeated_web_search_added_event() -> Result<(), Box<dyn Error>>
{
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.output_item.added","output_index":0,"item":{"type":"web_search_call","id":"ws_1","action":{"query":"rust async"}}}"#,
        r#"{"type":"response.output_item.added","output_index":0,"item":{"type":"web_search_call","id":"ws_1","action":{"query":"rust async tokio"}}}"#,
        r#"{"type":"response.output_item.added","output_index":1,"item":{"type":"web_search_call","id":"ws_2"}}"#,
        r#"{"type":"response.output_item.added","output_index":1,"item":{"type":"web_search_call","id":"ws_2"}}"#,
        r#"{"type":"response.output_item.done","output_index":0,"item":{"type":"web_search_call","id":"ws_1","action":{"query":"rust async tokio"}}}"#,
        r#"{"type":"response.completed","response":{"status":"completed"}}"#,
    ]));

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::WebSearchStart {
                id: "ws_1".to_owned(),
                query: "rust async".to_owned(),
            },
            StreamEvent::WebSearchStart {
                id: "ws_2".to_owned(),
                query: String::new(),
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "ws_1".to_owned(),
                    query: "rust async tokio".to_owned(),
                    sources: Vec::new(),
                },
            },
            StreamEvent::WebSearchEnd {
                search: WebSearchContent {
                    id: "ws_2".to_owned(),
                    query: String::new(),
                    sources: Vec::new(),
                },
            },
            done(StopReason::Stop, None),
        ],
        "repeated added events"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_handles_empty_sse_frames_missing_items_and_snapshot_items()
-> Result<(), Box<dyn Error>> {
    let raw_sse = "\n\ndata:   \n\ndata: {\"type\":\"response.output_item.added\"}\n\ndata: {\"type\":\"response.output_item.done\"}\n\ndata: {\"type\":\"response.output_text.annotation.added\"}\n\ndata: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\"}}\n\n";
    let events = collect(
        &ScriptedTransport::streaming(raw_sse),
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;
    assert_eq!(events, [done(StopReason::Stop, None)]);

    let json_body = json!({
        "status": "completed",
        "output": [
            {
                "type": "reasoning",
                "id": "rs_snap",
                "summary": [{ "type": "summary_text", "text": "thinking..." }],
                "encrypted_content": "enc_snap"
            },
            {
                "type": "web_search_call",
                "id": "ws_snap",
                "action": { "query": "lemma" }
            },
            {
                "type": "function_call",
                "id": "fc_snap",
                "call_id": "call_snap",
                "name": "read_file",
                "arguments": "{\"path\":\"a.txt\"}"
            },
            {
                "type": "message",
                "content": [{
                    "type": "output_text",
                    "text": "Found it.",
                    "annotations": [{
                        "type": "url_citation",
                        "url": "https://example.com",
                        "title": "Example"
                    }]
                }]
            }
        ]
    });
    let snap_events = collect(
        &ScriptedTransport::streaming(&json_body.to_string()),
        endpoint(ApiFormat::OpenAiResponses),
        json_request(),
    )
    .await?;
    assert!(
        snap_events
            .iter()
            .any(|e| matches!(e, StreamEvent::ThinkingStart)),
        "snapshot reasoning emitted"
    );
    assert!(
        snap_events
            .iter()
            .any(|e| matches!(e, StreamEvent::ToolCallEnd { .. })),
        "snapshot tool call emitted"
    );
    assert!(
        snap_events
            .iter()
            .any(|e| matches!(e, StreamEvent::WebSearchEnd { .. })),
        "snapshot web search with annotations emitted"
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_streams_every_parallel_tool_call_in_order() -> Result<(), Box<dyn Error>>
{
    let mut lines: String = (0..140)
        .map(|index| {
            let event = json!({
                "type": "response.output_item.added",
                "output_index": index,
                "item": {
                    "type": "function_call",
                    "id": format!("fc_{index}"),
                    "call_id": format!("c{index}"),
                    "name": "bash",
                    "arguments": "{}"
                }
            });
            format!("data: {event}\n\n")
        })
        .collect();
    lines.push_str(
        "data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\"}}\n\n",
    );

    let events = collect(
        &ScriptedTransport::streaming(&lines),
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    let ended: Vec<&str> = events
        .iter()
        .filter_map(|event| match event {
            StreamEvent::ToolCallEnd { call } => Some(call.id.as_str()),
            _ => None,
        })
        .collect();
    let expected: Vec<String> = (0..140).map(|index| format!("c{index}")).collect();
    assert_eq!(ended, expected);
    assert_eq!(events.last(), Some(&done(StopReason::ToolUse, None)));
    Ok(())
}

#[tokio::test]
async fn openai_responses_discards_negative_token_counters() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.completed","response":{"status":"completed","usage":{"input_tokens":-1,"input_tokens_details":{"cached_tokens":-1},"output_tokens":-1,"output_tokens_details":{"reasoning_tokens":-1}}}}"#,
    ]));

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    assert_eq!(events, [done(StopReason::Stop, Some(Usage::default()))]);
    Ok(())
}

#[tokio::test]
async fn openai_responses_rejects_a_call_without_a_call_id_or_a_name() -> Result<(), Box<dyn Error>>
{
    let completed = r#"{"type":"response.completed","response":{"status":"completed"}}"#;
    let bodies = [
        r#"{"type":"response.output_item.done","output_index":0,"item":{"type":"function_call","id":"fc_1","name":"bash","arguments":"{}"}}"#,
        r#"{"type":"response.output_item.done","output_index":0,"item":{"type":"function_call","id":"fc_1","call_id":"call_1","arguments":"{}"}}"#,
        r#"{"type":"response.output_item.added","output_index":0,"item":{"type":"function_call","id":"fc_1","name":"bash","arguments":"{}"}}"#,
        r#"{"type":"response.output_item.added","output_index":0,"item":{"type":"function_call","id":"fc_1","call_id":"call_1","arguments":"{}"}}"#,
    ];
    for body in bodies {
        let error = collect(
            &ScriptedTransport::streaming(&sse(&[body, completed])),
            endpoint(ApiFormat::OpenAiResponses),
            streaming_request(),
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
            r#"{"status":"completed","output":[{"type":"function_call","id":"fc_1","name":"bash","arguments":"{}"}]}"#,
        ),
        endpoint(ApiFormat::OpenAiResponses),
        json_request(),
    )
    .await
    .err()
    .ok_or("accepted a JSON call without a call id")?;
    assert_classified(
        &error,
        &Failure::new(FailureReason::EndpointMismatch, String::new()),
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_reports_a_stream_cut_inside_a_call_as_interrupted()
-> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.output_item.added","output_index":0,"item":{"type":"function_call","id":"fc_1","name":"bash","arguments":""}}"#,
        r#"{"type":"response.function_call_arguments.delta","output_index":0,"item_id":"fc_1","delta":"{\"command\":"}"#,
    ]));

    let outcomes = collect_outcomes(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    let [Err(error)] = &outcomes[..] else {
        return Err(format!("expected only the interruption: {outcomes:?}").into());
    };
    assert_classified(
        error,
        &Failure::new(FailureReason::ReplyInterrupted, String::new()),
    );
    Ok(())
}

#[tokio::test]
async fn openai_responses_ignores_events_of_a_call_that_ended() -> Result<(), Box<dyn Error>> {
    let transport = ScriptedTransport::streaming(&sse(&[
        r#"{"type":"response.output_item.done","item":{"type":"function_call","id":"fc_1","call_id":"call_1","name":"read_file","arguments":"{\"path\":\"a.txt\"}"}}"#,
        r#"{"type":"response.function_call_arguments.delta","item_id":"fc_1","delta":"{}"}"#,
        r#"{"type":"response.output_item.done","item":{"type":"function_call","id":"fc_1","call_id":"call_1","name":"read_file","arguments":"{}"}}"#,
        r#"{"type":"response.completed","response":{"status":"completed"}}"#,
    ]));

    let events = collect(
        &transport,
        endpoint(ApiFormat::OpenAiResponses),
        streaming_request(),
    )
    .await?;

    assert_eq!(
        events,
        [
            StreamEvent::ToolCallStart {
                id: "call_1".to_owned(),
                name: "read_file".to_owned(),
            },
            StreamEvent::ToolCallDelta {
                delta: r#"{"path":"a.txt"}"#.to_owned(),
            },
            StreamEvent::ToolCallEnd {
                call: signed_call("call_1", "fc_1"),
            },
            done(StopReason::ToolUse, None),
        ]
    );
    Ok(())
}
