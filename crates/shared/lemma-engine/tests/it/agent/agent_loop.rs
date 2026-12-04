//! One turn of `AgentLoop` over a scripted model: stream folding, the history the model sees, cancellation, and
//! missing tree entries.

use std::error::Error;

use lemma_engine::agent::{LoopError, TurnEvent, TurnInput};
use lemma_engine::model::{ApiFormat, ContentBlock, Message, StopReason, StreamEvent, ThinkingContent};
use lemma_engine::session::MessageStatus;
use lemma_engine::tool::CancelToken;
use serde_json::json;
use uuid::Uuid;

use super::common::{Fixture, Script, call, done, text, text_block, thinking, tool_end};

#[tokio::test]
async fn stream_events_fold_into_the_stored_answer() -> Result<(), Box<dyn Error>> {
    let event = Ok::<_, String>;
    let notes = json!({ "path": "notes.txt" });
    let cases: [(&str, Script, Option<&str>, &[&str]); 6] = [
        (
            "the end of a streamed call replaces it",
            vec![
                event(StreamEvent::ToolCallStart { id: "call-1".into(), name: "read_file".into() }),
                event(StreamEvent::ToolCallDelta { delta: "{\"path\":".into() }),
                event(StreamEvent::ToolCallDelta { delta: "\"draft.txt\"}".into() }),
                tool_end("call-1", "read_file", notes.clone()),
                done(StopReason::ToolUse),
            ],
            None,
            &[r#"call call-1 read_file {"path":"notes.txt"}"#],
        ),
        (
            "a call cut off keeps arguments that do not parse as a string",
            vec![
                event(StreamEvent::ToolCallStart { id: "call-2".into(), name: "write_file".into() }),
                event(StreamEvent::ToolCallDelta { delta: "{\"pa".into() }),
                done(StopReason::ToolUse),
            ],
            None,
            &[r#"call call-2 write_file "{\"pa""#],
        ),
        (
            "text blocks join without a separator and stray fragments are dropped",
            vec![
                text("Hi"),
                event(StreamEvent::ToolCallDelta { delta: "{\"path\":".into() }),
                event(StreamEvent::TextEnd),
                text(" there"),
                done(StopReason::Stop),
            ],
            None,
            &["text Hi there"],
        ),
        (
            "the first text ends the thinking before it",
            vec![
                event(StreamEvent::ThinkingStart),
                thinking("why"),
                event(StreamEvent::ThinkingEnd { signature: Some("sig".into()) }),
                event(StreamEvent::TextStart),
                text("an"),
                text("swer"),
                event(StreamEvent::TextEnd),
                done(StopReason::Stop),
            ],
            None,
            &["thinking why Some(\"sig\") ended", "text answer"],
        ),
        (
            "a tool-use stop without tool calling ends the turn with the thinking settled",
            vec![
                thinking("a tool would help"),
                tool_end("call-1", "read_file", notes.clone()),
                done(StopReason::ToolUse),
            ],
            None,
            &["thinking a tool would help None ended", r#"call call-1 read_file {"path":"notes.txt"}"#],
        ),
        (
            "a stream failing midway keeps the partial answer",
            vec![text("Hi"), Err("connection reset".into())],
            Some("connection reset"),
            &["text Hi"],
        ),
    ];

    for (case, script, error, blocks) in cases {
        let fixture = Fixture::new(vec![script]).await?;
        let (result, events) = fixture.run(TurnInput { tool_calling: false, ..fixture.input() }).await;
        let [_, answer] = fixture.messages().await?.try_into().map_err(|messages| format!("{case}: {messages:?}"))?;

        let expected = error.map_or(Ok(()), |message| Err(format!("model error: {message}")));
        assert_eq!(result.map_err(|e| e.to_string()), expected, "{case}");
        assert_eq!(answer.body.content().iter().map(describe).collect::<Vec<_>>(), blocks, "{case}");
        let status = if error.is_some() { MessageStatus::Error } else { MessageStatus::Done };
        assert_eq!(
            (answer.status, answer.error.as_deref(), answer.api_format, answer.model.as_deref()),
            (status, error, Some(ApiFormat::OpenAiCompatible), Some("m")),
            "{case}"
        );
        let last = match events.last() {
            Some(TurnEvent::TurnFailed { message, .. }) => Some(message.as_str()),
            Some(TurnEvent::AssistantDone { .. }) => None,
            other => return Err(format!("{case}: last event {other:?}").into()),
        };
        assert_eq!(last, error, "{case}");
    }
    Ok(())
}

#[tokio::test]
async fn the_model_sees_the_branch_path_without_unanswered_calls_or_empty_answers() -> Result<(), Box<dyn Error>> {
    let cases = [
        (
            true,
            vec![
                "user: text start",
                "assistant: call a1",
                "tool a1: text ok",
                "assistant: text partial text",
                "assistant: thinking some reasoning None open",
                "user: text hello",
            ],
        ),
        (false, vec!["user: text start", "assistant: text partial text", "user: text hello"]),
    ];
    for (tool_calling, expected) in cases {
        let fixture = Fixture::new(Vec::new()).await?;
        let assistant = |content| Message::Assistant { content, stop_reason: StopReason::ToolUse, usage: None };
        let call_block = |id: &str| ContentBlock::ToolCall(call(id, "read_file", json!({})));
        let reasoning =
            ThinkingContent { thinking: "some reasoning".into(), signature: None, started_at: None, finished_at: None };

        let user = fixture.store(None, Message::User { content: vec![text_block("start")] }).await?;
        fixture.store(Some(user), assistant(vec![text_block("sibling answer")])).await?;
        let answered = fixture.store(Some(user), assistant(vec![call_block("a1"), call_block("u_partial")])).await?;
        let result = Message::ToolResult {
            tool_call_id: "a1".into(),
            tool_name: "read_file".into(),
            content: vec![text_block("ok")],
            is_error: false,
        };
        let result = fixture.store(Some(answered), result).await?;
        let text_and_call =
            fixture.store(Some(result), assistant(vec![text_block("partial text"), call_block("u_text")])).await?;
        let content = vec![ContentBlock::Thinking(reasoning), call_block("u_thinking")];
        let thinking_and_call = fixture.store(Some(text_and_call), assistant(content)).await?;
        let empty_and_call =
            fixture.store(Some(thinking_and_call), assistant(vec![text_block(""), call_block("u_only")])).await?;
        let empty = fixture.store(Some(empty_and_call), assistant(vec![text_block("")])).await?;

        fixture.run(TurnInput { parent_id: Some(empty), tool_calling, ..fixture.input() }).await.0?;

        let seen: Vec<_> = fixture.requests()[0].messages.iter().map(describe_message).collect();
        assert_eq!(seen, expected, "tool calling {tool_calling}");
    }
    Ok(())
}

#[tokio::test]
async fn cancelling_settles_the_streaming_answer_or_stops_before_the_first_step() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new(vec![vec![text("partial")]]).await?;
    let cancel = CancelToken::new();
    let cancel_on_delta = |event: TurnEvent| {
        if matches!(event, TurnEvent::Delta { .. }) {
            cancel.cancel();
        }
    };
    fixture.agent_loop.run_turn(fixture.input(), &cancel_on_delta, &cancel).await?;
    let [_, answer] = fixture.messages().await?.try_into().map_err(|messages| format!("{messages:?}"))?;
    let partial =
        Message::Assistant { content: vec![text_block("partial")], stop_reason: StopReason::Aborted, usage: None };
    assert_eq!((answer.status, &answer.body), (MessageStatus::Aborted, &partial));
    assert_eq!(fixture.leaf_id().await?, Some(answer.id));

    let fixture = Fixture::new(Vec::new()).await?;
    let input = fixture.input();
    let user_id = input.user_message_id;
    fixture.agent_loop.run_turn(input, &|_| {}, &cancel).await?;
    let ids: Vec<_> = fixture.messages().await?.iter().map(|message| message.id).collect();
    assert_eq!((ids, fixture.leaf_id().await?), (vec![user_id], Some(user_id)), "only the user message");
    Ok(())
}

#[tokio::test]
async fn a_missing_session_or_context_message_ends_the_turn_as_not_found() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new(Vec::new()).await?;
    let missing = Uuid::new_v4();
    let cases = [
        (TurnInput { session_id: missing, ..fixture.input() }, 0),
        (TurnInput { parent_id: Some(missing), ..fixture.input() }, 1),
    ];
    for (input, stored) in cases {
        let (result, _) = fixture.run(input).await;
        let found = matches!(&result, Err(LoopError::NotFound(message)) if message.contains(&missing.to_string()));
        assert!(found, "{result:?}");
        assert_eq!(fixture.messages().await?.len(), stored, "{result:?}");
    }
    Ok(())
}

fn describe(block: &ContentBlock) -> String {
    match block {
        ContentBlock::Text(text) => format!("text {}", text.text),
        ContentBlock::Thinking(thinking) => {
            let end = if thinking.finished_at.is_some() { "ended" } else { "open" };
            format!("thinking {} {:?} {end}", thinking.thinking, thinking.signature)
        }
        ContentBlock::ToolCall(call) if call.arguments == json!({}) => format!("call {}", call.id),
        ContentBlock::ToolCall(call) => format!("call {} {} {}", call.id, call.name, call.arguments),
    }
}

fn describe_message(message: &Message) -> String {
    let blocks: Vec<_> = message.content().iter().map(describe).collect();
    match message {
        Message::User { .. } => format!("user: {}", blocks.join(" | ")),
        Message::Assistant { .. } => format!("assistant: {}", blocks.join(" | ")),
        Message::ToolResult { tool_call_id, .. } => format!("tool {tool_call_id}: {}", blocks.join(" | ")),
    }
}
