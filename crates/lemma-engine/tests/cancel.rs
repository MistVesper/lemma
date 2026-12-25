//! Session cancellation mid-stream, pre-request at step 0, during multi-tool
//! batches, and with queued inputs.

mod common;

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::{FutureExt, StreamExt, stream};
use lemma_core::{
    Adapter, BoxEventStream, ContentBlock, Message, ModelError, ModelRequest, StopReason,
    StreamEvent, TextContent, ToolCall,
};
use lemma_engine::agent::{InputDelivery, InputDisposition, SendInputRequest, SessionEventKind};
use lemma_exec::tool::CancelToken;
use lemma_store::session::MessageStatus;
use serde_json::json;
use tokio::sync::Notify;

use crate::common::{logged_messages, setup, text_block, watch_events};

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
struct SlowShellWithSiblingAdapter {
    steps: AtomicUsize,
}

impl Adapter for SlowShellWithSiblingAdapter {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let step = self.steps.fetch_add(1, Ordering::SeqCst);
        if step > 0 {
            return Ok(Box::pin(stream::iter([
                Ok(StreamEvent::TextDelta {
                    delta: "recovered".into(),
                }),
                Ok(StreamEvent::Done {
                    stop_reason: StopReason::Stop,
                    usage: None,
                }),
            ])));
        }
        let command = if cfg!(windows) {
            "ping -n 30 127.0.0.1"
        } else {
            "sleep 30"
        };
        Ok(Box::pin(stream::iter([
            Ok(StreamEvent::ToolCallEnd {
                call: ToolCall::from_value("call-1", "shell", json!({ "command": command }), None),
            }),
            Ok(StreamEvent::ToolCallEnd {
                call: ToolCall::from_value(
                    "call-2",
                    "write_file",
                    json!({ "path": "never.txt", "content": "nope" }),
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
struct GateThenText(Arc<Notify>);

impl Adapter for GateThenText {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.0.notified().await;
        Ok(Box::pin(stream::iter([
            Ok(StreamEvent::TextDelta { delta: "ok".into() }),
            Ok(StreamEvent::Done {
                stop_reason: StopReason::Stop,
                usage: None,
            }),
        ])))
    }
}

#[tokio::test]
async fn cancel_mid_stream_clears_queued_follow_up_and_settles_as_aborted()
-> Result<(), Box<dyn Error>> {
    let env = setup(StalledAdapter, false).await?;

    env.agent.abort_session(env.session_id).await;
    env.agent.send_input(env.request()).await?;
    let mut live = Box::pin(watch_events(&env.agent, env.session_id, 0)?);
    let mut events = Vec::new();
    while let Some(ev) = live.next().await {
        if matches!(ev.kind, SessionEventKind::TextDelta { .. }) {
            let queued = env
                .agent
                .send_input(SendInputRequest {
                    content: "queued follow-up".to_owned(),
                    delivery: InputDelivery::FollowUp,
                    ..env.request()
                })
                .await?;
            assert_eq!(queued.disposition, InputDisposition::QueuedFollowUp);
            env.agent.abort_session(env.session_id).await;
        }
        events.push(ev);
    }

    assert!(events.iter().any(|ev| matches!(
        &ev.kind,
        SessionEventKind::QueueUpdated { items } if items.is_empty()
    )));
    assert!(matches!(
        events.last().map(|ev| &ev.kind),
        Some(SessionEventKind::TurnAborted)
    ));

    let messages = logged_messages(&env.sessions, env.session_id).await?;
    assert_eq!(messages.len(), 2);
    let assistant = &messages[1];
    assert_eq!(assistant.status, MessageStatus::Aborted);
    assert_eq!(
        assistant.body,
        Message::Assistant {
            content: vec![ContentBlock::Text(TextContent {
                text: "partial".into()
            })],
            stop_reason: StopReason::Aborted,
            usage: None,
        }
    );
    let session = env.sessions.find(env.session_id);
    assert_eq!(session.and_then(|c| c.leaf_id), Some(assistant.id));
    Ok(())
}

#[tokio::test]
async fn abort_during_tool_call_closes_remaining_sibling_tools_so_next_turn_succeeds()
-> Result<(), Box<dyn Error>> {
    let env = setup(
        SlowShellWithSiblingAdapter {
            steps: AtomicUsize::new(0),
        },
        true,
    )
    .await?;

    env.agent.send_input(env.request()).await?;
    let mut live = Box::pin(watch_events(&env.agent, env.session_id, 0)?);
    let mut events = Vec::new();
    while let Some(ev) = live.next().await {
        if matches!(ev.kind, SessionEventKind::ToolCallStarted { .. }) {
            env.agent.abort_session(env.session_id).await;
        }
        events.push(ev);
    }

    assert!(matches!(
        events.last().map(|ev| &ev.kind),
        Some(SessionEventKind::TurnAborted)
    ));
    let messages = logged_messages(&env.sessions, env.session_id).await?;
    let bodies: Vec<_> = messages.iter().map(|m| &m.body).collect();
    assert!(
        matches!(
            bodies[..],
            [
                Message::User { .. },
                Message::Assistant { .. },
                Message::ToolResult { .. },
                Message::ToolResult { .. },
                Message::Assistant { .. }
            ]
        ),
        "sibling call-2 receives synthetic cancelled ToolResult and the turn closes as aborted: {bodies:?}"
    );
    assert_eq!(messages[3].body.content(), [text_block("Cancelled.")]);
    assert_eq!(
        messages[4].status,
        MessageStatus::Aborted,
        "{:?}",
        messages[4]
    );
    let session = env.sessions.find(env.session_id);
    assert_eq!(session.and_then(|c| c.leaf_id), Some(messages[4].id));

    let next_events = env
        .run(SendInputRequest {
            content: "continue after cancel".to_owned(),
            ..env.request()
        })
        .await?;
    assert!(matches!(
        next_events.last().map(|ev| &ev.kind),
        Some(SessionEventKind::TurnDone)
    ));
    Ok(())
}

#[tokio::test]
async fn abort_before_first_stream_delta_settles_empty_aborted_assistant()
-> Result<(), Box<dyn Error>> {
    let gate = Arc::new(Notify::new());
    let env = setup(GateThenText(Arc::clone(&gate)), false).await?;

    env.agent.send_input(env.request()).await?;
    let mut live = Box::pin(watch_events(&env.agent, env.session_id, 0)?);
    while let Some(ev) = live.next().await {
        if matches!(ev.kind, SessionEventKind::TurnStarted { .. }) {
            env.agent.abort_session(env.session_id).await;
        }
    }
    let tree = env.agent.list_messages(env.session_id).await?;
    assert_eq!(tree.messages.len(), 2);
    assert_eq!(tree.messages[1].status, MessageStatus::Aborted);
    assert_eq!(tree.leaf_id, Some(tree.messages[1].id));

    gate.notify_waiters();
    Ok(())
}

#[test]
fn cancelled_completes_at_once_for_a_token_cancelled_earlier() {
    let token = CancelToken::new();
    token.cancel();
    assert_eq!(token.cancelled().now_or_never(), Some(()));
}
