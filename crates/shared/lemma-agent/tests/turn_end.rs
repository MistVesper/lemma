//! Turns that end without running a tool, or on a model, store, or tree failure.

mod common;

use std::error::Error;

use futures::{StreamExt, stream};
use serde_json::json;
use sqlx::{AssertSqlSafe, SqlitePool};
use uuid::Uuid;

use lemma_agent::TurnEvent;
use lemma_core::{ContentBlock, StopReason, StreamEvent, ToolCall};
use lemma_model::{Adapter, BoxEventStream, ModelError, ModelRequest};
use lemma_session::MessageStatus;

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
                    started_at: None,
                    finished_at: None,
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

    let events: Vec<_> = env.agent.start(env.request()).await?.collect().await;

    assert!(
        matches!(events.last(), Some(TurnEvent::AssistantDone { .. })),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, TurnEvent::ToolStarted { .. })),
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

    let events: Vec<_> = env.agent.start(env.request()).await?.collect().await;

    assert!(
        matches!(
            events.last(),
            Some(TurnEvent::TurnFailed { message, .. }) if message.contains("HTTP 429: rate limited")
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

    let events: Vec<_> = env.agent.start(env.request()).await?.collect().await;

    assert!(
        matches!(
            events.last(),
            Some(TurnEvent::TurnFailed { message, .. }) if message.starts_with("store error:")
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
    let trigger = format!(
        "CREATE TRIGGER dangle_parent AFTER UPDATE OF last_model ON sessions \
         BEGIN UPDATE messages SET parent_id = X'{}' WHERE session_id = NEW.id; END",
        missing.simple()
    );
    sqlx::raw_sql(AssertSqlSafe(trigger)).execute(&db).await?;

    let events: Vec<_> = env.agent.start(env.request()).await?.collect().await;

    assert!(
        matches!(
            events.last(),
            Some(TurnEvent::TurnFailed { message, .. })
                if message.starts_with("not found:") && message.contains(&missing.to_string())
        ),
        "{events:?}"
    );
    let messages = env.sessions.all_messages(env.session_id).await?;
    assert_eq!(messages.len(), 1, "only the user message: {messages:?}");
    Ok(())
}
