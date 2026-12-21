//! Branching with `BranchTarget`, replay signature isolation across providers
//! and models, and empty-shell assistant sanitization in model history.

mod common;

use std::error::Error;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use chrono::DateTime;
use futures::stream;
use lemma_core::{
    Adapter, BoxEventStream, ContentBlock, Message, ModelError, ModelRequest, StopReason,
    StreamEvent, TextContent, ThinkingContent, ThinkingReplay, ToolCall, ToolCallReplay,
};
use lemma_engine::agent::{BranchTarget, SendInputRequest, SessionEventKind};
use lemma_store::db;
use lemma_store::session::{Message as StoredMessage, MessageStatus};
use serde_json::json;
use uuid::Uuid;

use crate::common::{append_logged, logged_messages, setup};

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
        body,
        status: MessageStatus::Done,
        failure: None,
        provider_id: None,
        model: None,
        api_format: None,
        label: None,
        created_at: now,
    }
}

fn call_with_replay(id: &str, replay: Option<ToolCallReplay>) -> ContentBlock {
    ContentBlock::ToolCall(ToolCall::from_value(
        id,
        "read_file",
        json!({ "path": "notes.txt" }),
        replay,
    ))
}

fn call(id: &str) -> ContentBlock {
    call_with_replay(id, None)
}

fn text(text: &str) -> ContentBlock {
    ContentBlock::Text(TextContent {
        text: text.to_owned(),
    })
}

#[tokio::test]
async fn branching_by_parent_id_selects_the_branch_history_and_emits_parents()
-> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let env = setup(&db, RecordingAdapter(Arc::clone(&recorded)), true).await?;

    let first_events = env
        .run(SendInputRequest {
            content: "root one".to_owned(),
            ..env.request()
        })
        .await?;

    let first_messages = logged_messages(&env.sessions, env.session_id).await?;
    let root_user_id = first_messages[0].id;
    let first_assistant_id = first_messages[1].id;

    assert!(
        matches!(
            first_events.first().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnStarted {
                message_id,
                parent_id: None,
                ..
            }) if *message_id == root_user_id
        ),
        "root TurnStarted has None parent: {first_events:?}"
    );
    assert!(
        first_events.iter().any(|ev| matches!(
            &ev.kind,
            SessionEventKind::StepStarted {
                message_id,
                parent_id,
                ..
            } if *message_id == first_assistant_id && *parent_id == root_user_id
        )),
        "StepStarted carries user parent: {first_events:?}"
    );

    let branch_events = env
        .run(SendInputRequest {
            content: "branched question".to_owned(),
            branch: BranchTarget::Message(first_assistant_id),
            ..env.request()
        })
        .await?;

    let _ = env
        .run(SendInputRequest {
            content: "fresh root".to_owned(),
            branch: BranchTarget::Root,
            ..env.request()
        })
        .await?;

    let requests = recorded.lock().unwrap_or_else(PoisonError::into_inner);
    assert_eq!(requests.len(), 3, "three turns recorded");
    assert_eq!(
        requests[1]
            .iter()
            .map(Message::visible_text)
            .collect::<Vec<_>>(),
        ["root one", "reply", "branched question"]
    );
    assert_eq!(
        requests[2]
            .iter()
            .map(Message::visible_text)
            .collect::<Vec<_>>(),
        ["fresh root"]
    );
    assert!(matches!(
        branch_events.first().map(|ev| &ev.kind),
        Some(SessionEventKind::TurnStarted {
            parent_id: Some(parent),
            ..
        }) if *parent == first_assistant_id
    ));
    Ok(())
}

#[tokio::test]
async fn unanswered_tool_calls_empty_shells_and_foreign_replay_signatures_are_sanitized()
-> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let recorded = Arc::new(Mutex::new(Vec::new()));
    let env = setup(&db, RecordingAdapter(Arc::clone(&recorded)), true).await?;

    let user = stored(
        env.session_id,
        None,
        Message::User {
            content: vec![text("start")],
        },
    );
    let mut same_origin_assistant = stored(
        env.session_id,
        Some(user.id),
        Message::Assistant {
            content: vec![
                ContentBlock::Thinking(ThinkingContent {
                    thinking: "same-origin thought".to_owned(),
                    replay: Some(ThinkingReplay::Anthropic {
                        signature: "keep-sig".to_owned(),
                    }),
                    started_at: None,
                    finished_at: None,
                }),
                call_with_replay(
                    "a1",
                    Some(ToolCallReplay::Gemini {
                        thought_signature: "keep-call-sig".to_owned(),
                    }),
                ),
                call("u_partial"),
            ],
            stop_reason: StopReason::ToolUse,
            usage: None,
        },
    );
    same_origin_assistant.provider_id = Some(env.provider_id);
    same_origin_assistant.model = Some("m".to_owned());

    let tool_result = stored(
        env.session_id,
        Some(same_origin_assistant.id),
        Message::ToolResult {
            tool_call_id: "a1".to_owned(),
            tool_name: "read_file".to_owned(),
            content: vec![text("ok")],
            is_error: false,
            details: None,
            started_at: None,
            finished_at: None,
        },
    );

    let mut foreign_model_assistant = stored(
        env.session_id,
        Some(tool_result.id),
        Message::Assistant {
            content: vec![
                ContentBlock::Thinking(ThinkingContent {
                    thinking: String::new(),
                    replay: Some(ThinkingReplay::AnthropicRedacted {
                        data: "foreign-redacted".to_owned(),
                    }),
                    started_at: None,
                    finished_at: None,
                }),
                ContentBlock::Thinking(ThinkingContent {
                    thinking: "foreign reasoning".to_owned(),
                    replay: Some(ThinkingReplay::Anthropic {
                        signature: "drop-sig".to_owned(),
                    }),
                    started_at: None,
                    finished_at: None,
                }),
                text("partial text"),
                call("u_text"),
            ],
            stop_reason: StopReason::ToolUse,
            usage: None,
        },
    );
    foreign_model_assistant.provider_id = Some(env.provider_id);
    foreign_model_assistant.model = Some("other-model".to_owned());

    let unsigned_thinking_only_shell = stored(
        env.session_id,
        Some(foreign_model_assistant.id),
        Message::Assistant {
            content: vec![
                ContentBlock::Thinking(ThinkingContent {
                    thinking: "orphan reasoning".to_owned(),
                    replay: None,
                    started_at: None,
                    finished_at: None,
                }),
                call("u_thinking"),
            ],
            stop_reason: StopReason::Aborted,
            usage: None,
        },
    );
    let mut unsigned_shell = unsigned_thinking_only_shell;
    unsigned_shell.status = MessageStatus::Aborted;

    let mut empty_placeholder = stored(
        env.session_id,
        Some(unsigned_shell.id),
        Message::Assistant {
            content: vec![text("")],
            stop_reason: StopReason::Aborted,
            usage: None,
        },
    );
    empty_placeholder.status = MessageStatus::Aborted;

    append_logged(
        &env.sessions,
        &[
            &user,
            &same_origin_assistant,
            &tool_result,
            &foreign_model_assistant,
            &unsigned_shell,
            &empty_placeholder,
        ],
    )
    .await?;

    let _ = env
        .run(SendInputRequest {
            branch: BranchTarget::Message(empty_placeholder.id),
            ..env.request()
        })
        .await?;

    let requests = recorded.lock().unwrap_or_else(PoisonError::into_inner);
    let sent = &requests[0];
    assert_eq!(
        sent.len(),
        5,
        "empty and unsigned-thinking-only assistant shells dropped: {sent:?}"
    );
    assert!(matches!(
        &sent[1].content()[0],
        ContentBlock::Thinking(t) if t.replay.is_some()
    ));
    assert!(matches!(
        &sent[1].content()[1],
        ContentBlock::ToolCall(c) if c.id == "a1" && c.replay.is_some()
    ));
    assert_eq!(sent[3].visible_text(), "partial text");
    assert_eq!(
        sent[3].content().len(),
        2,
        "empty foreign redacted thought dropped, visible thought + text kept"
    );
    assert!(matches!(
        &sent[3].content()[0],
        ContentBlock::Thinking(t) if t.thinking == "foreign reasoning" && t.replay.is_none()
    ));
    assert_eq!(sent[4].visible_text(), "hello");
    Ok(())
}
