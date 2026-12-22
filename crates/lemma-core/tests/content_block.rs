//! Content blocks and tool results stored with optional timing and UI details fields.

use lemma_core::{
    ContentBlock, Message, ThinkingContent, ThinkingReplay, ToolCall, ToolCallReplay,
    WebSearchContent, WebSearchSource, block_payload_bytes,
};
use serde_json::json;

#[test]
fn blocks_and_tool_results_load_without_optional_fields() -> Result<(), serde_json::Error> {
    let thinking: ThinkingContent = serde_json::from_str(r#"{"thinking":"considering"}"#)?;
    let call: ToolCall =
        serde_json::from_str(r#"{"id":"call-1","name":"read_file","arguments":{}}"#)?;
    let result: Message = serde_json::from_str(
        r#"{"role":"tool_result","tool_call_id":"call-1","tool_name":"read_file","content":[],"is_error":false}"#,
    )?;

    assert_eq!(thinking.replay, None, "thinking replay defaults");
    assert_eq!(thinking.started_at, None, "thinking start defaults");
    assert_eq!(thinking.finished_at, None, "thinking finish defaults");
    assert!(
        ContentBlock::Thinking(thinking).is_visible(),
        "nonempty thinking is visible"
    );
    assert_eq!(call.id, "call-1", "tool call id round-trips");
    assert_eq!(call.replay, None, "tool call replay defaults");
    let Message::ToolResult {
        details,
        started_at,
        finished_at,
        ..
    } = &result
    else {
        panic!("expected Message::ToolResult, got {result:?}");
    };
    assert_eq!(*details, None, "tool result details defaults");
    assert_eq!(*started_at, None, "tool result start defaults");
    assert_eq!(*finished_at, None, "tool result finish defaults");
    assert_eq!(
        result.tool_calls().count(),
        0,
        "non-assistant message has no tool calls"
    );
    let encoded = serde_json::to_string(&result)?;
    assert!(
        !encoded.contains("started_at") && !encoded.contains("details"),
        "absent optional fields stay out of stored JSON: {encoded}"
    );

    let with_details = Message::ToolResult {
        tool_call_id: "call-2".to_owned(),
        tool_name: "write_file".to_owned(),
        content: Vec::new(),
        is_error: false,
        details: Some(json!({ "path": "notes.txt", "bytes": 5 })),
        started_at: None,
        finished_at: None,
    };
    let round_tripped: Message = serde_json::from_str(&serde_json::to_string(&with_details)?)?;
    assert_eq!(
        round_tripped, with_details,
        "tool result details round-trips"
    );

    let opaque = ContentBlock::Thinking(ThinkingContent {
        thinking: String::new(),
        replay: Some(ThinkingReplay::OpenAiResponses {
            id: "rs_1".to_owned(),
            encrypted_content: Some("enc_1".to_owned()),
        }),
        started_at: None,
        finished_at: None,
    });
    assert!(!opaque.is_visible(), "empty encrypted thinking is hidden");
    let signed_call = ContentBlock::ToolCall(ToolCall::from_value(
        "call_0",
        "read_file",
        json!({ "path": "a.txt" }),
        Some(ToolCallReplay::Gemini {
            thought_signature: "sig_g".to_owned(),
        }),
    ));
    assert!(signed_call.is_visible(), "tool call is visible");
    let web_search = ContentBlock::WebSearch(WebSearchContent {
        id: "ws_1".to_owned(),
        query: "rust async".to_owned(),
        sources: vec![WebSearchSource {
            title: "Rust Async Book".to_owned(),
            url: "https://rust-lang.github.io/async-book/".to_owned(),
            snippet: String::new(),
        }],
    });
    assert!(web_search.is_visible(), "web search block is visible");
    assert_eq!(
        web_search.plain_text(),
        None,
        "web search has no plain text"
    );
    for block in [opaque, signed_call, web_search] {
        let decoded: ContentBlock = serde_json::from_str(&serde_json::to_string(&block)?)?;
        assert_eq!(decoded, block, "replay block round-trips");
    }

    let raw_array = ToolCall::from_raw_arguments("c1", "bash", "[1, 2]", None);
    assert!(raw_array.arguments.is_empty());
    assert!(
        raw_array
            .invalid_arguments
            .as_deref()
            .is_some_and(|m| m.contains("expected a JSON object"))
    );

    let val_number = ToolCall::from_value("c2", "bash", json!(42), None);
    assert!(val_number.arguments.is_empty());
    assert!(
        val_number
            .invalid_arguments
            .as_deref()
            .is_some_and(|m| m.contains("expected a JSON object"))
    );
    Ok(())
}

#[test]
fn every_string_a_block_sends_counts_toward_its_payload() {
    let thinking = |replay| {
        ContentBlock::Thinking(ThinkingContent {
            thinking: "why".to_owned(),
            replay: Some(replay),
            started_at: None,
            finished_at: None,
        })
    };
    let call = |raw, replay| {
        ContentBlock::ToolCall(ToolCall::from_raw_arguments(
            "c1",
            "bash",
            raw,
            Some(replay),
        ))
    };
    let cases = [
        (
            thinking(ThinkingReplay::Anthropic {
                signature: "sign".to_owned(),
            }),
            "why".len() + "sign".len(),
        ),
        (
            thinking(ThinkingReplay::AnthropicRedacted {
                data: "hidden".to_owned(),
            }),
            "why".len() + "hidden".len(),
        ),
        (
            thinking(ThinkingReplay::OpenAiResponses {
                id: "rs1".to_owned(),
                encrypted_content: Some("sealed".to_owned()),
            }),
            "why".len() + "rs1".len() + "sealed".len(),
        ),
        (
            thinking(ThinkingReplay::Gemini {
                thought_signature: "thought".to_owned(),
            }),
            "why".len() + "thought".len(),
        ),
        (
            call(
                r#"{"command":["ls",1]}"#,
                ToolCallReplay::OpenAiResponses {
                    item_id: "fc1".to_owned(),
                },
            ),
            "c1".len() + "bash".len() + "command".len() + "ls".len() + "fc1".len(),
        ),
        (
            call(
                "[1]",
                ToolCallReplay::Gemini {
                    thought_signature: "thought".to_owned(),
                },
            ),
            "c1".len() + "bash".len() + "expected a JSON object, got [1]".len() + "thought".len(),
        ),
        (
            ContentBlock::WebSearch(WebSearchContent {
                id: "ws1".to_owned(),
                query: "rust".to_owned(),
                sources: vec![WebSearchSource {
                    title: "Rust".to_owned(),
                    url: "https://rust-lang.org".to_owned(),
                    snippet: "A language".to_owned(),
                }],
            }),
            "ws1".len()
                + "rust".len()
                + "Rust".len()
                + "https://rust-lang.org".len()
                + "A language".len(),
        ),
    ];

    for (block, expected) in cases {
        assert_eq!(block_payload_bytes(&block), expected, "{block:?}");
    }
}
