//! Turn cancellation mid-stream and during tool execution.

mod common;

use std::error::Error;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::{FutureExt, StreamExt, stream};
use serde_json::json;

use lemma_agent::TurnEvent;
use lemma_core::{ContentBlock, Message, StopReason, StreamEvent, TextContent, ToolCall};
use lemma_model::{Adapter, BoxEventStream, ModelError, ModelRequest};
use lemma_session::{MessageBody, MessageStatus};
use lemma_tool::CancelToken;

use crate::common::setup;

#[derive(Debug)]
struct StalledAdapter;

impl Adapter for StalledAdapter {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let head = stream::iter([Ok(StreamEvent::TextDelta {
            delta: "partial".into(),
        })]);
        Ok(Box::pin(head.chain(stream::pending())))
    }
}

#[derive(Debug)]
struct SlowBashAdapter {
    steps: AtomicUsize,
}

impl Adapter for SlowBashAdapter {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.steps.fetch_add(1, Ordering::SeqCst);
        let command = if cfg!(windows) {
            "ping -n 30 127.0.0.1"
        } else {
            "sleep 30"
        };
        Ok(Box::pin(stream::iter([
            Ok(StreamEvent::ToolCallEnd {
                call: ToolCall {
                    id: "call-1".into(),
                    name: "bash".into(),
                    arguments: json!({ "command": command }),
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

#[tokio::test]
async fn cancel_mid_stream_settles_placeholder_as_aborted() -> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let env = setup(&db, StalledAdapter, false).await?;

    let mut live = Box::pin(env.agent.start(env.request()).await?);
    let mut user_message_id = None;
    while let Some(ev) = live.next().await {
        if let TurnEvent::UserAppended { id, .. } = &ev {
            user_message_id = Some(*id);
        }
        if matches!(ev, TurnEvent::Delta { .. })
            && let Some(id) = user_message_id
        {
            env.agent.abort(id);
        }
    }

    let messages = env.sessions.all_messages(env.session_id).await?;
    assert_eq!(messages.len(), 2, "user message and assistant placeholder");
    let assistant = &messages[1];
    assert_eq!(
        assistant.status,
        MessageStatus::Aborted,
        "placeholder status"
    );
    assert_eq!(
        assistant.body,
        MessageBody(Message::Assistant {
            content: vec![ContentBlock::Text(TextContent {
                text: "partial".into()
            })],
            stop_reason: StopReason::Aborted,
            usage: None,
        }),
        "settled body keeps the streamed text"
    );
    let session = env.sessions.find(env.session_id).await?;
    assert_eq!(session.and_then(|c| c.leaf_id), Some(assistant.id), "leaf");
    Ok(())
}

#[tokio::test]
async fn abort_during_tool_call_stops_process_and_ends_before_next_step()
-> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let env = setup(
        &db,
        SlowBashAdapter {
            steps: AtomicUsize::new(0),
        },
        true,
    )
    .await?;

    let mut live = Box::pin(env.agent.start(env.request()).await?);
    let mut user_message_id = None;
    let mut events = Vec::new();
    while let Some(ev) = live.next().await {
        if let TurnEvent::UserAppended { id, .. } = &ev {
            user_message_id = Some(*id);
        }
        if matches!(ev, TurnEvent::ToolStarted { .. })
            && let Some(id) = user_message_id
        {
            env.agent.abort(id);
        }
        events.push(ev);
    }

    assert!(
        matches!(events.last(), Some(TurnEvent::TurnAborted { .. })),
        "turn aborts before next step: {events:?}"
    );
    let messages = env.sessions.all_messages(env.session_id).await?;
    let roles: Vec<&str> = messages.iter().map(|m| m.role()).collect();
    assert_eq!(
        roles,
        ["user", "assistant", "tool"],
        "no second assistant step started"
    );
    let session = env.sessions.find(env.session_id).await?;
    assert_eq!(
        session.and_then(|c| c.leaf_id),
        Some(messages[2].id),
        "leaf points to cancelled tool result"
    );
    Ok(())
}

#[test]
fn cancelled_completes_at_once_for_a_token_cancelled_earlier() {
    let token = CancelToken::new();
    token.cancel();

    assert_eq!(
        token.cancelled().now_or_never(),
        Some(()),
        "an earlier cancel is already observed"
    );
}
