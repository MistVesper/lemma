//! A turn whose first model step calls a tool.

mod common;

use std::error::Error;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use futures::stream;
use serde_json::json;

use lemma_core::{Adapter, BoxEventStream, ModelError, ModelRequest};
use lemma_core::{ContentBlock, Message, StopReason, StreamEvent, ToolCall};
use lemma_engine::agent::SessionEventKind;
use lemma_store::db;
use lemma_store::session::MessageStatus;

use crate::common::{logged_messages, setup};

#[derive(Debug)]
struct ToolThenText {
    steps: AtomicUsize,
    second_context: Arc<AtomicUsize>,
}

impl Adapter for ToolThenText {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let events = if self.steps.fetch_add(1, Ordering::SeqCst) == 0 {
            vec![
                Ok(StreamEvent::ThinkingDelta {
                    delta: "choose a tool".into(),
                }),
                Ok(StreamEvent::ToolCallEnd {
                    call: ToolCall::from_value("call-1", "missing_tool", json!({}), None),
                }),
                Ok(StreamEvent::Done {
                    stop_reason: StopReason::ToolUse,
                    usage: None,
                }),
            ]
        } else {
            self.second_context
                .store(req.messages.len(), Ordering::SeqCst);
            vec![
                Ok(StreamEvent::ThinkingDelta {
                    delta: "answer now".into(),
                }),
                Ok(StreamEvent::TextDelta {
                    delta: "all done".into(),
                }),
                Ok(StreamEvent::Done {
                    stop_reason: StopReason::Stop,
                    usage: None,
                }),
            ]
        };
        Ok(Box::pin(stream::iter(events)))
    }
}

#[tokio::test]
async fn a_tool_call_extends_one_branch_and_moves_the_leaf_to_the_final_answer()
-> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let second_context = Arc::new(AtomicUsize::new(0));
    let adapter = ToolThenText {
        steps: AtomicUsize::new(0),
        second_context: Arc::clone(&second_context),
    };
    let env = setup(&db, adapter, true).await?;

    let _ = env.run(env.request()).await?;

    let messages = logged_messages(&env.sessions, env.session_id).await?;
    let roles: Vec<&str> = messages.iter().map(|m| m.role()).collect();
    assert_eq!(
        roles,
        ["user", "assistant", "tool", "assistant"],
        "roles in order"
    );
    let parents: Vec<_> = messages.iter().map(|m| m.parent_id).collect();
    assert_eq!(
        parents,
        [
            None,
            Some(messages[0].id),
            Some(messages[1].id),
            Some(messages[2].id)
        ],
        "each message continues the previous one"
    );
    assert!(
        messages.iter().all(|m| m.status == MessageStatus::Done),
        "statuses: {messages:?}"
    );
    let Some(call) = messages[1].body.tool_calls().next() else {
        return Err("assistant message has no tool call".into());
    };
    assert_eq!(call.id, "call-1", "assistant keeps tool call");
    for index in [1, 3] {
        let thinking = messages[index]
            .body
            .content()
            .iter()
            .find_map(|block| match block {
                ContentBlock::Thinking(thinking) => Some(thinking),
                _ => None,
            });
        let Some(thinking) = thinking else {
            return Err(format!("message {index} has no thinking block").into());
        };
        let (Some(started), Some(finished)) = (thinking.started_at, thinking.finished_at) else {
            return Err(format!("message {index} has no thinking timing").into());
        };
        assert!(started <= finished, "thinking finish follows its start");
    }
    let Message::ToolResult {
        tool_call_id,
        is_error,
        started_at,
        finished_at,
        ..
    } = &messages[2].body
    else {
        return Err(format!("not a tool result: {:?}", messages[2].body).into());
    };
    let (Some(tool_started), Some(tool_finished)) = (*started_at, *finished_at) else {
        return Err("tool result has no persisted timing".into());
    };
    assert!(
        tool_started <= tool_finished,
        "tool finish follows its start"
    );
    assert_eq!(tool_call_id, "call-1", "the result answers the call");
    assert!(is_error, "an unknown tool reports an error");
    assert_eq!(messages[3].body.visible_text(), "all done", "final answer");
    assert_eq!(
        second_context.load(Ordering::SeqCst),
        3,
        "the second step sees the user message, the call, and its result"
    );
    let session = env.sessions.find(env.session_id).await?;
    assert_eq!(
        session.and_then(|c| c.leaf_id),
        Some(messages[3].id),
        "leaf"
    );
    Ok(())
}

#[tokio::test]
async fn malformed_tool_arguments_return_an_in_step_error_result_and_replay_valid_empty_object()
-> Result<(), Box<dyn Error>> {
    #[derive(Debug)]
    struct MalformedToolAdapter {
        seen_second_step: Arc<Mutex<Option<Vec<Message>>>>,
    }

    impl Adapter for MalformedToolAdapter {
        async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
            let mut guard = self
                .seen_second_step
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if guard.is_none() {
                *guard = Some(Vec::new());
                Ok(Box::pin(stream::iter([
                    Ok(StreamEvent::ToolCallStart {
                        id: "bad-1".into(),
                        name: "bash".into(),
                    }),
                    Ok(StreamEvent::ToolCallEnd {
                        call: ToolCall::from_raw_arguments("bad-1", "bash", "{broken json", None),
                    }),
                    Ok(StreamEvent::Done {
                        stop_reason: StopReason::ToolUse,
                        usage: None,
                    }),
                ])))
            } else {
                *guard = Some(req.messages);
                Ok(Box::pin(stream::iter([
                    Ok(StreamEvent::TextDelta {
                        delta: "self-healed".into(),
                    }),
                    Ok(StreamEvent::Done {
                        stop_reason: StopReason::Stop,
                        usage: None,
                    }),
                ])))
            }
        }
    }

    let db = db::in_memory().await?;
    let seen = Arc::new(Mutex::new(None));
    let env = setup(
        &db,
        MalformedToolAdapter {
            seen_second_step: Arc::clone(&seen),
        },
        true,
    )
    .await?;

    let events = env.run(env.request()).await?;
    assert!(
        events
            .iter()
            .any(|e| matches!(e.kind, SessionEventKind::TurnDone)),
        "completed after self-healing"
    );
    let step2_history = seen
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .ok_or("step 2 never ran")?;
    let replayed_call = step2_history
        .iter()
        .find_map(|m| match m {
            Message::Assistant { content, .. } => content.iter().find_map(|b| match b {
                ContentBlock::ToolCall(c) => Some(c),
                _ => None,
            }),
            _ => None,
        })
        .ok_or("missing replayed ToolCall")?;
    assert!(
        replayed_call.arguments.is_empty() && replayed_call.invalid_arguments.is_none(),
        "replayed call carries valid empty JSON object map: {replayed_call:?}"
    );
    let tool_err = step2_history
        .iter()
        .find_map(|m| match m {
            Message::ToolResult {
                content, is_error, ..
            } => Some((*is_error, content[0].plain_text().unwrap_or_default())),
            _ => None,
        })
        .ok_or("missing ToolResult")?;
    assert!(
        tool_err.0 && tool_err.1.contains("invalid tool arguments"),
        "model received syntax error diagnostic: {tool_err:?}"
    );
    Ok(())
}
