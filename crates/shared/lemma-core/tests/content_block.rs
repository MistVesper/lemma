//! Content blocks and tool results stored with optional timing and UI details fields.

use lemma_core::{Message, ThinkingContent, ToolCall};
use serde_json::json;

#[test]
fn blocks_and_tool_results_load_without_optional_fields() -> Result<(), serde_json::Error> {
    let thinking: ThinkingContent =
        serde_json::from_str(r#"{"thinking":"considering","signature":null}"#)?;
    let call: ToolCall =
        serde_json::from_str(r#"{"id":"call-1","name":"read_file","arguments":{}}"#)?;
    let result: Message = serde_json::from_str(
        r#"{"role":"tool_result","tool_call_id":"call-1","tool_name":"read_file","content":[],"is_error":false}"#,
    )?;

    assert_eq!(thinking.started_at, None, "thinking start defaults");
    assert_eq!(thinking.finished_at, None, "thinking finish defaults");
    assert_eq!(call.id, "call-1", "tool call id round-trips");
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
    Ok(())
}
