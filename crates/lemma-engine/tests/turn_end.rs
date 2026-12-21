//! Turns that end without running a tool, on a model or tree failure, or
//! despite a store index failure.

mod common;

use std::error::Error;
use std::sync::Arc;

use chrono::Utc;
use futures::{StreamExt, stream};
use lemma_store::db::{self, DbPool};
use serde_json::json;
use tokio::sync::Notify;
use uuid::Uuid;

use lemma_core::failure;
use lemma_core::{Adapter, BoxEventStream, ModelError, ModelRequest};
use lemma_core::{ContentBlock, Message, StopReason, StreamEvent, ToolCall};
use lemma_engine::agent::{InputDelivery, SendInputRequest, SessionEventKind};
use lemma_proto::lemma::v1;
use lemma_store::session::{Message as StoredMessage, MessageStatus};

use crate::common::{append_logged, logged_messages, setup};

#[derive(Debug)]
struct AsksForTool;

impl Adapter for AsksForTool {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Ok(Box::pin(stream::iter([
            Ok(StreamEvent::ThinkingDelta {
                delta: "a tool would help".into(),
            }),
            Ok(StreamEvent::ToolCallEnd {
                call: ToolCall::from_value(
                    "call-1",
                    "read_file",
                    json!({ "path": "notes.txt" }),
                    None,
                ),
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
        Err(ModelError::new(failure::resource_exhausted(
            v1::resource_exhausted::Reason::RateLimited,
            "HTTP 429: rate limited".to_owned(),
        )))
    }
}

#[derive(Debug)]
struct ClosesPool(DbPool);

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
    let db = db::in_memory().await?;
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
    let messages = logged_messages(&env.sessions, env.session_id).await?;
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
            .tool_calls()
            .map(|call| &call.id)
            .collect::<Vec<_>>(),
        ["call-1"],
        "the unanswered call is kept"
    );
    let thinking = assistant
        .body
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
    let db = db::in_memory().await?;
    let env = setup(&db, Refuses, false).await?;

    let events = env.run(env.request()).await?;

    let rate_limited = failure::resource_exhausted(
        v1::resource_exhausted::Reason::RateLimited,
        "HTTP 429: rate limited".to_owned(),
    );
    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnError { failure }) if *failure == rate_limited
        ),
        "{events:?}"
    );
    let messages = logged_messages(&env.sessions, env.session_id).await?;
    assert_eq!(messages[1].status, MessageStatus::Error, "{messages:?}");
    assert_eq!(
        messages[1].failure,
        Some(rate_limited),
        "the stored reply keeps the provider's classification: {messages:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_closed_database_still_finishes_the_turn_in_the_log() -> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let env = setup(&db, ClosesPool(db.clone()), false).await?;

    let events = env.run(env.request()).await?;

    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnDone)
        ),
        "{events:?}"
    );
    let messages = logged_messages(&env.sessions, env.session_id).await?;
    let roles: Vec<_> = messages.iter().map(StoredMessage::role).collect();
    assert_eq!(
        roles,
        ["user", "assistant"],
        "the log keeps the turn the index missed"
    );
    Ok(())
}

#[tokio::test]
async fn a_leaf_missing_from_the_tree_ends_the_turn_as_not_found() -> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let env = setup(&db, AsksForTool, false).await?;
    let missing = Uuid::new_v4();
    let dangling_assistant = StoredMessage {
        id: Uuid::new_v4(),
        session_id: env.session_id,
        parent_id: Some(missing),
        body: Message::Assistant {
            content: Vec::new(),
            stop_reason: StopReason::Stop,
            usage: None,
        },
        status: MessageStatus::Done,
        failure: None,
        provider_id: None,
        model: None,
        api_format: None,
        label: None,
        created_at: Utc::now(),
    };
    append_logged(&env.sessions, &[&dangling_assistant]).await?;

    let events = env.run(env.request()).await?;

    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnError { failure })
                if failure.detail.starts_with("not found:")
                    && failure.detail.contains(&missing.to_string())
        ),
        "{events:?}"
    );
    let messages = logged_messages(&env.sessions, env.session_id).await?;
    let [dangling, user, closing] = messages.as_slice() else {
        return Err(format!("expected dangling, user, and closing reply: {messages:?}").into());
    };
    assert_eq!(dangling.id, dangling_assistant.id);
    assert_eq!(user.role(), "user");
    assert_eq!(
        closing.parent_id,
        Some(user.id),
        "the failed turn is closed"
    );
    assert_eq!(closing.status, MessageStatus::Error);
    assert!(
        closing
            .failure
            .as_ref()
            .is_some_and(|failure| failure.detail.starts_with("not found:")),
        "the failure cause is kept: {closing:?}"
    );
    assert_eq!(closing.model.as_deref(), Some("m"));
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
            Err(ModelError::new(failure::unavailable(
                v1::unavailable::Reason::ReplyInterrupted,
                "stream failed".to_owned(),
            )))
        }));
        Ok(Box::pin(s))
    }
}

#[tokio::test]
async fn a_failing_stream_clears_pending_follow_up_queue_before_turn_error()
-> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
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
            Some(SessionEventKind::TurnError { failure })
                if failure.detail == "stream failed"
        ),
        "terminal event is TurnError: {events:?}"
    );
    Ok(())
}
