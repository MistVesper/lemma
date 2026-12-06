//! Model stream events folded into the persisted assistant message.

mod common;

use std::error::Error;

use futures::{StreamExt, stream};
use serde_json::json;
use sqlx::SqlitePool;

use lemma_agent::TurnEvent;
use lemma_core::{ContentBlock, StopReason, StreamEvent, TextContent, ToolCall};
use lemma_model::{Adapter, BoxEventStream, ModelError, ModelRequest};
use lemma_session::{Message as StoredMessage, MessageStatus};

use crate::common::setup;

#[derive(Debug)]
struct Scripted(Vec<Result<StreamEvent, String>>);

impl Adapter for Scripted {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let events: Vec<_> = self
            .0
            .iter()
            .cloned()
            .map(|event| event.map_err(ModelError::new))
            .collect();
        Ok(Box::pin(stream::iter(events)))
    }
}

async fn answer(
    db: &SqlitePool,
    events: Vec<Result<StreamEvent, String>>,
) -> Result<(Vec<TurnEvent>, StoredMessage), Box<dyn Error>> {
    let env = setup(db, Scripted(events), false).await?;
    let turn_events: Vec<_> = env.agent.start(env.request()).await?.collect().await;
    let answer = env
        .sessions
        .all_messages(env.session_id)
        .await?
        .pop()
        .ok_or("the session has no messages")?;
    Ok((turn_events, answer))
}

fn text(text: &str) -> ContentBlock {
    ContentBlock::Text(TextContent {
        text: text.to_owned(),
    })
}

#[tokio::test]
async fn a_tool_call_streamed_from_start_to_end_is_stored_once() -> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let call = ToolCall {
        id: "call-1".into(),
        name: "read_file".into(),
        arguments: json!({ "path": "notes.txt" }),
        started_at: None,
        finished_at: None,
    };
    let events = vec![
        Ok(StreamEvent::ToolCallStart {
            id: "call-1".into(),
            name: "read_file".into(),
        }),
        Ok(StreamEvent::ToolCallDelta {
            delta: "{\"path\":".into(),
        }),
        Ok(StreamEvent::ToolCallDelta {
            delta: "\"notes.txt\"}".into(),
        }),
        Ok(StreamEvent::ToolCallEnd { call: call.clone() }),
        Ok(StreamEvent::Done {
            stop_reason: StopReason::ToolUse,
            usage: None,
        }),
    ];

    let (turn_events, answer) = answer(&db, events).await?;

    assert!(
        matches!(turn_events.last(), Some(TurnEvent::AssistantDone { .. })),
        "{turn_events:?}"
    );
    assert_eq!(
        answer.body.0.content(),
        [ContentBlock::ToolCall(call)],
        "one block for the streamed call"
    );
    Ok(())
}

#[tokio::test]
async fn a_fragment_outside_an_open_tool_call_leaves_the_text_intact() -> Result<(), Box<dyn Error>>
{
    let db = lemma_db::in_memory().await?;
    let events = vec![
        Ok(StreamEvent::TextDelta { delta: "Hi".into() }),
        Ok(StreamEvent::ToolCallDelta {
            delta: "{\"path\":".into(),
        }),
        Ok(StreamEvent::TextDelta {
            delta: " there".into(),
        }),
        Ok(StreamEvent::Done {
            stop_reason: StopReason::Stop,
            usage: None,
        }),
    ];

    let (turn_events, answer) = answer(&db, events).await?;

    assert!(
        matches!(turn_events.last(), Some(TurnEvent::AssistantDone { .. })),
        "{turn_events:?}"
    );
    assert_eq!(answer.body.0.content(), [text("Hi there")], "content");
    Ok(())
}

#[tokio::test]
async fn a_stream_failing_midway_keeps_the_partial_answer_as_an_error() -> Result<(), Box<dyn Error>>
{
    let db = lemma_db::in_memory().await?;
    let events = vec![
        Ok(StreamEvent::TextDelta { delta: "Hi".into() }),
        Err("connection reset".to_owned()),
    ];

    let (turn_events, answer) = answer(&db, events).await?;

    assert!(
        matches!(
            turn_events.last(),
            Some(TurnEvent::TurnFailed { message, .. }) if message == "connection reset"
        ),
        "{turn_events:?}"
    );
    assert_eq!(answer.status, MessageStatus::Error, "status");
    assert_eq!(answer.error.as_deref(), Some("connection reset"), "error");
    assert_eq!(answer.body.0.content(), [text("Hi")], "partial answer");
    Ok(())
}
