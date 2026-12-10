//! Turns that end without running a tool, or on a model, store, or tree failure.

mod common;

use std::error::Error;
use std::sync::Arc;

use chrono::Utc;
use futures::{StreamExt, stream};
use serde_json::json;
use sqlx::SqlitePool;
use tokio::sync::Notify;
use uuid::Uuid;

use lemma_agent::{InputDelivery, SendInputRequest, SessionEventKind};
use lemma_core::{ContentBlock, Message, StopReason, StreamEvent, ToolCall};
use lemma_model::{Adapter, BoxEventStream, ModelError, ModelRequest};
use lemma_session::{Message as StoredMessage, MessageBody, MessageStatus};

use crate::common::setup;

#[derive(Debug)]
struct AsksForTool;

impl Adapter for AsksForTool {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Ok(Box::pin(stream::iter([
            Ok(StreamEvent::ThinkingDelta {
                delta: "a tool would help".into(),
            }),
            Ok(StreamEvent::ToolCallEnd {
                call: ToolCall {
                    id: "call-1".into(),
                    name: "read_file".into(),
                    arguments: json!({ "path": "notes.txt" }),
                    replay: None,
                },
            }),
            Ok(StreamEvent::Done {
                stop_reason: StopReason::ToolUse,
                usage: None,
            }),
        ])))
    }
}

#[derive(Debug)]
struct Refuses;

impl Adapter for Refuses {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Err(ModelError::new("HTTP 429: rate limited".to_owned()))
    }
}

#[derive(Debug)]
struct ClosesPool(SqlitePool);

impl Adapter for ClosesPool {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.0.close().await;
        Ok(Box::pin(stream::iter([Ok(StreamEvent::Done {
            stop_reason: StopReason::Stop,
            usage: None,
        })])))
    }
}

#[tokio::test]
async fn a_tool_use_stop_without_tools_ends_the_turn_on_that_step() -> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let env = setup(&db, AsksForTool, false).await?;

    let events = env.run(env.request()).await?;

    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnDone)
        ),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event.kind, SessionEventKind::ToolCallStarted { .. })),
        "no tool runs: {events:?}"
    );
    let messages = env.sessions.all_messages(env.session_id).await?;
    let roles: Vec<&str> = messages.iter().map(|m| m.role()).collect();
    assert_eq!(
        roles,
        ["user", "assistant"],
        "the turn stops after one step"
    );
    let assistant = &messages[1];
    assert_eq!(assistant.status, MessageStatus::Done, "{assistant:?}");
    assert_eq!(
        assistant
            .body
            .0
            .tool_calls()
            .map(|call| &call.id)
            .collect::<Vec<_>>(),
        ["call-1"],
        "the unanswered call is kept"
    );
    let thinking = assistant
        .body
        .0
        .content()
        .iter()
        .find_map(|block| match block {
            ContentBlock::Thinking(thinking) => Some(thinking),
            _ => None,
        })
        .ok_or("no thinking block")?;
    assert!(
        thinking.finished_at.is_some(),
        "the thinking is settled: {thinking:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_refused_model_call_ends_the_turn_with_the_model_message() -> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let env = setup(&db, Refuses, false).await?;

    let events = env.run(env.request()).await?;

    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnError { message }) if message.contains("HTTP 429: rate limited")
        ),
        "{events:?}"
    );
    let messages = env.sessions.all_messages(env.session_id).await?;
    assert_eq!(messages[1].status, MessageStatus::Error, "{messages:?}");
    Ok(())
}

#[tokio::test]
async fn a_closed_database_ends_the_turn_with_a_store_error() -> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let env = setup(&db, ClosesPool(db.clone()), false).await?;

    let events = env.run(env.request()).await?;

    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnError { message }) if message.starts_with("store error:")
        ),
        "{events:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_leaf_missing_from_the_tree_ends_the_turn_as_not_found() -> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let env = setup(&db, AsksForTool, false).await?;
    let missing = Uuid::new_v4();
    let dangling_assistant = StoredMessage {
        id: Uuid::new_v4(),
        session_id: env.session_id,
        parent_id: Some(missing),
        body: MessageBody(Message::Assistant {
            content: Vec::new(),
            stop_reason: StopReason::Stop,
            usage: None,
        }),
        status: MessageStatus::Done,
        error: None,
        provider_id: None,
        model: None,
        api_format: None,
        label: None,
        created_at: Utc::now(),
    };
    let assistant_id = dangling_assistant.id;
    env.sessions.append_message(dangling_assistant).await?;
    env.sessions
        .update_leaf(env.session_id, assistant_id)
        .await?;

    let events = env.run(env.request()).await?;

    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnError { message })
                if message.starts_with("not found:") && message.contains(&missing.to_string())
        ),
        "{events:?}"
    );
    let messages = env.sessions.all_messages(env.session_id).await?;
    assert_eq!(
        messages.len(),
        2,
        "dangling assistant and new user: {messages:?}"
    );
    Ok(())
}

#[derive(Debug)]
struct FailsAfterGate(Arc<Notify>);

impl Adapter for FailsAfterGate {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let gate = Arc::clone(&self.0);
        let s = stream::once(async {
            Ok(StreamEvent::TextDelta {
                delta: "start".into(),
            })
        })
        .chain(stream::once(async move {
            gate.notified().await;
            Err(ModelError::new("stream failed".to_owned()))
        }));
        Ok(Box::pin(s))
    }
}

#[tokio::test]
async fn a_failing_stream_clears_pending_follow_up_queue_before_turn_error()
-> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let gate = Arc::new(Notify::new());
    let env = setup(&db, FailsAfterGate(Arc::clone(&gate)), false).await?;

    env.agent.send_input(env.request()).await?;
    let mut watch = Box::pin(env.agent.watch_session(env.session_id, 0).await?);
    let mut events = Vec::new();
    while let Some(ev) = watch.next().await {
        if matches!(ev.kind, SessionEventKind::TextDelta { .. }) {
            env.agent
                .send_input(SendInputRequest {
                    content: "queued".to_owned(),
                    delivery: InputDelivery::FollowUp,
                    ..env.request()
                })
                .await?;
            gate.notify_one();
        }
        events.push(ev);
    }

    assert!(
        events.iter().any(|ev| matches!(
            &ev.kind,
            SessionEventKind::QueueUpdated { items } if items.is_empty()
        )),
        "failing turn emits empty QueueUpdated when clearing pending follow-up: {events:?}"
    );
    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnError { message }) if message == "stream failed"
        ),
        "terminal event is TurnError: {events:?}"
    );
    Ok(())
}
