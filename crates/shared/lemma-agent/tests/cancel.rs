//! Session cancellation mid-stream, during tool execution, and with queued inputs.

mod common;

use std::error::Error;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::{FutureExt, StreamExt, stream};
use serde_json::json;

use lemma_agent::{InputDelivery, InputDisposition, SendInputRequest, SessionEventKind};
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
struct SlowBashWithSiblingAdapter {
    steps: AtomicUsize,
}

impl Adapter for SlowBashWithSiblingAdapter {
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
                    replay: None,
                },
            }),
            Ok(StreamEvent::ToolCallEnd {
                call: ToolCall {
                    id: "call-2".into(),
                    name: "write_file".into(),
                    arguments: json!({ "path": "never.txt", "content": "nope" }),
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

#[tokio::test]
async fn cancel_mid_stream_clears_queued_follow_up_and_settles_as_aborted()
-> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let env = setup(&db, StalledAdapter, false).await?;

    env.agent.abort_session(env.session_id);
    env.agent.send_input(env.request()).await?;
    let mut live = Box::pin(env.agent.watch_session(env.session_id, 0).await?);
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
            assert_eq!(
                queued.disposition,
                InputDisposition::QueuedFollowUp,
                "follow-up queued while running"
            );
            env.agent.abort_session(env.session_id);
        }
        events.push(ev);
    }

    assert!(
        events.iter().any(|ev| matches!(
            &ev.kind,
            SessionEventKind::QueueUpdated { items } if items.is_empty()
        )),
        "abort emits empty QueueUpdated when clearing queue: {events:?}"
    );
    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnAborted)
        ),
        "terminal event is TurnAborted: {events:?}"
    );

    let messages = env.sessions.all_messages(env.session_id).await?;
    assert_eq!(messages.len(), 2, "queued follow-up never ran");
    let assistant = &messages[1];
    assert_eq!(
        assistant.status,
        MessageStatus::Aborted,
        "aborted assistant status"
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
    assert_eq!(
        session.and_then(|c| c.leaf_id),
        Some(assistant.id),
        "leaf points to aborted assistant"
    );
    Ok(())
}

#[tokio::test]
async fn abort_during_tool_call_stops_process_skips_remaining_tools_and_ends_before_next_step()
-> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let env = setup(
        &db,
        SlowBashWithSiblingAdapter {
            steps: AtomicUsize::new(0),
        },
        true,
    )
    .await?;

    env.agent.send_input(env.request()).await?;
    let mut live = Box::pin(env.agent.watch_session(env.session_id, 0).await?);
    let mut events = Vec::new();
    while let Some(ev) = live.next().await {
        if matches!(ev.kind, SessionEventKind::ToolCallStarted { .. }) {
            env.agent.abort_session(env.session_id);
        }
        events.push(ev);
    }

    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnAborted)
        ),
        "turn aborts before next step: {events:?}"
    );
    let messages = env.sessions.all_messages(env.session_id).await?;
    let roles: Vec<&str> = messages.iter().map(|m| m.role()).collect();
    assert_eq!(
        roles,
        ["user", "assistant", "tool"],
        "second sibling tool and second assistant step did not run"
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
