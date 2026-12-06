//! Branching with `BranchTarget` and sanitizing unanswered tool calls in
//! model history.

mod common;

use std::error::Error;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use chrono::DateTime;
use futures::{StreamExt, stream};
use serde_json::json;
use uuid::Uuid;

use lemma_agent::{BranchTarget, TurnEvent, TurnRequest};
use lemma_core::{
    ContentBlock, Message, StopReason, StreamEvent, TextContent, ThinkingContent, ToolCall,
};
use lemma_model::{Adapter, BoxEventStream, ModelError, ModelRequest};
use lemma_session::{Message as StoredMessage, MessageBody, MessageStatus};

use crate::common::setup;

static NEXT_MILLIS: AtomicI64 = AtomicI64::new(1_710_000_000_000);

#[derive(Debug)]
struct RecordingAdapter(Arc<Mutex<Vec<Vec<Message>>>>);

impl Adapter for RecordingAdapter {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(req.messages);
        Ok(Box::pin(stream::iter([
            Ok(StreamEvent::TextDelta {
                delta: "reply".to_owned(),
            }),
            Ok(StreamEvent::Done {
                stop_reason: StopReason::Stop,
                usage: None,
            }),
        ])))
    }
}

fn stored(session_id: Uuid, parent_id: Option<Uuid>, body: Message) -> StoredMessage {
    let now = DateTime::from_timestamp_millis(NEXT_MILLIS.fetch_add(1, Ordering::Relaxed))
        .unwrap_or_default();
    StoredMessage {
        id: Uuid::new_v4(),
        session_id,
        parent_id,
        body: MessageBody(body),
        status: MessageStatus::Done,
        error: None,
        provider_id: None,
        model: None,
        api_format: None,
        label: None,
        created_at: now,
        updated_at: now,
    }
}

fn call(id: &str) -> ContentBlock {
    ContentBlock::ToolCall(ToolCall {
        id: id.to_owned(),
        name: "read_file".to_owned(),
        arguments: json!({ "path": "notes.txt" }),
        started_at: None,
        finished_at: None,
    })
}

fn text(text: &str) -> ContentBlock {
    ContentBlock::Text(TextContent {
        text: text.to_owned(),
    })
}

#[tokio::test]
async fn branching_by_parent_id_selects_the_branch_history_and_emits_parents()
-> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let env = setup(&db, RecordingAdapter(Arc::clone(&recorded)), true).await?;

    let first_events: Vec<_> = env
        .agent
        .start(TurnRequest {
            content: "root one".to_owned(),
            ..env.request()
        })
        .await?
        .collect()
        .await;

    let first_messages = env.sessions.all_messages(env.session_id).await?;
    let root_user_id = first_messages[0].id;
    let first_assistant_id = first_messages[1].id;

    assert!(
        matches!(
            first_events.first(),
            Some(TurnEvent::UserAppended {
                id,
                parent_id: None,
                ..
            }) if *id == root_user_id
        ),
        "root UserAppended has None parent: {first_events:?}"
    );
    assert!(
        matches!(
            first_events.get(1),
            Some(TurnEvent::AssistantStarted {
                id,
                parent_id,
                ..
            }) if *id == first_assistant_id && *parent_id == root_user_id
        ),
        "AssistantStarted carries user parent: {first_events:?}"
    );

    let sibling = stored(
        env.session_id,
        Some(first_assistant_id),
        Message::User {
            content: vec![text("sibling user")],
        },
    );
    env.sessions.append_message(sibling).await?;

    let branch_events: Vec<_> = env
        .agent
        .start(TurnRequest {
            content: "branched question".to_owned(),
            branch: BranchTarget::Message(first_assistant_id),
            ..env.request()
        })
        .await?
        .collect()
        .await;

    let _: Vec<_> = env
        .agent
        .start(TurnRequest {
            content: "fresh root".to_owned(),
            branch: BranchTarget::Root,
            ..env.request()
        })
        .await?
        .collect()
        .await;

    let requests = recorded.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(requests.len(), 3, "three turns recorded");
    assert_eq!(
        requests[1]
            .iter()
            .map(Message::visible_text)
            .collect::<Vec<_>>(),
        ["root one", "reply", "branched question"],
        "branched turn excludes sibling user message"
    );
    assert_eq!(
        requests[2]
            .iter()
            .map(Message::visible_text)
            .collect::<Vec<_>>(),
        ["fresh root"],
        "root branch sees no earlier history"
    );

    assert!(
        matches!(
            branch_events.first(),
            Some(TurnEvent::UserAppended {
                parent_id: Some(parent),
                ..
            }) if *parent == first_assistant_id
        ),
        "branched UserAppended carries parent_id: {branch_events:?}"
    );
    Ok(())
}

#[tokio::test]
async fn unanswered_tool_calls_and_empty_assistant_nodes_are_sanitized_with_tool_calling()
-> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let env = setup(&db, RecordingAdapter(Arc::clone(&recorded)), true).await?;

    let user = stored(
        env.session_id,
        None,
        Message::User {
            content: vec![text("start")],
        },
    );
    let answered_assistant = stored(
        env.session_id,
        Some(user.id),
        Message::Assistant {
            content: vec![call("a1"), call("u_partial")],
            stop_reason: StopReason::ToolUse,
            usage: None,
        },
    );
    let tool_result = stored(
        env.session_id,
        Some(answered_assistant.id),
        Message::ToolResult {
            tool_call_id: "a1".to_owned(),
            tool_name: "read_file".to_owned(),
            content: vec![text("ok")],
            is_error: false,
        },
    );
    let text_plus_unanswered = stored(
        env.session_id,
        Some(tool_result.id),
        Message::Assistant {
            content: vec![text("partial text"), call("u_text")],
            stop_reason: StopReason::ToolUse,
            usage: None,
        },
    );
    let thinking_plus_unanswered = stored(
        env.session_id,
        Some(text_plus_unanswered.id),
        Message::Assistant {
            content: vec![
                ContentBlock::Thinking(ThinkingContent {
                    thinking: "some reasoning".to_owned(),
                    signature: None,
                    started_at: None,
                    finished_at: None,
                }),
                call("u_thinking"),
            ],
            stop_reason: StopReason::ToolUse,
            usage: None,
        },
    );
    let empty_and_unanswered = stored(
        env.session_id,
        Some(thinking_plus_unanswered.id),
        Message::Assistant {
            content: vec![text(""), call("u_only")],
            stop_reason: StopReason::Aborted,
            usage: None,
        },
    );
    let empty_placeholder = stored(
        env.session_id,
        Some(empty_and_unanswered.id),
        Message::Assistant {
            content: vec![text("")],
            stop_reason: StopReason::Aborted,
            usage: None,
        },
    );
    for entry in [
        &user,
        &answered_assistant,
        &tool_result,
        &text_plus_unanswered,
        &thinking_plus_unanswered,
        &empty_and_unanswered,
        &empty_placeholder,
    ] {
        env.sessions.append_message(entry.clone()).await?;
    }

    let _: Vec<_> = env
        .agent
        .start(TurnRequest {
            branch: BranchTarget::Message(empty_placeholder.id),
            ..env.request()
        })
        .await?
        .collect()
        .await;

    let requests = recorded.lock().unwrap_or_else(PoisonError::into_inner);
    let sent = &requests[0];
    assert_eq!(sent.len(), 6, "empty assistant nodes dropped: {sent:?}");
    assert_eq!(
        sent[1]
            .tool_calls()
            .map(|c| c.id.as_str())
            .collect::<Vec<_>>(),
        ["a1"],
        "unanswered u_partial stripped while answered a1 kept"
    );
    assert!(
        matches!(&sent[2], Message::ToolResult { tool_call_id, .. } if tool_call_id == "a1"),
        "tool result preserved"
    );
    assert_eq!(sent[3].visible_text(), "partial text", "text kept");
    assert_eq!(
        sent[3].tool_calls().count(),
        0,
        "unanswered u_text stripped"
    );
    assert_eq!(
        sent[4].content().len(),
        1,
        "thinking kept and u_thinking stripped"
    );
    assert!(
        matches!(&sent[4].content()[0], ContentBlock::Thinking(t) if t.thinking == "some reasoning"),
        "thinking content intact"
    );
    assert_eq!(sent[5].visible_text(), "hello", "new user message");
    Ok(())
}
