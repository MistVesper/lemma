//! Session log failures: an unwritable or missing log rejects the input and leaves the
//! session and its list entry as they were, and a reply that cannot be saved ends the run.

mod common;

use std::error::Error;
use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::{StreamExt, stream};
use lemma_core::{
    Adapter, BoxEventStream, FailureReason, ModelError, ModelRequest, StopReason, StreamEvent,
    ToolCall,
};
use lemma_engine::agent::{AgentError, InputDelivery, SendInputRequest, SessionEventKind};
use lemma_store::session::MessageStatus;
use serde_json::json;
use tokio::sync::Notify;

use crate::common::{logged_messages, setup, watch_events};

#[derive(Debug, Default)]
struct ToolThenText(AtomicUsize);

impl Adapter for ToolThenText {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let events = if self.0.fetch_add(1, Ordering::SeqCst) == 0 {
            vec![
                Ok(StreamEvent::ToolCallEnd {
                    call: ToolCall::from_value("call-1", "missing_tool", json!({}), None),
                }),
                Ok(StreamEvent::Done {
                    stop_reason: StopReason::ToolUse,
                    usage: None,
                }),
            ]
        } else {
            vec![
                Ok(StreamEvent::TextDelta {
                    delta: "done".into(),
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
async fn a_missing_log_rejects_the_input_before_the_turn_starts() -> Result<(), Box<dyn Error>> {
    let env = setup(ToolThenText::default(), true).await?;
    fs::remove_file(env.session_log())?;

    let result = env.agent.send_input(env.request()).await;

    assert!(
        matches!(result, Err(AgentError::Store(_))),
        "missing jsonl rejected synchronously on send_input: {result:?}"
    );
    Ok(())
}

#[tokio::test]
async fn an_unwritable_log_rejects_the_input_and_the_session_recovers() -> Result<(), Box<dyn Error>>
{
    let env = setup(ToolThenText::default(), true).await?;
    let log = env.session_log();
    let listed = env.sessions.list_sessions();
    let writable = fs::metadata(&log)?.permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&log, read_only)?;

    let rejected = env.agent.send_input(env.request()).await;
    fs::set_permissions(&log, writable)?;

    assert!(
        matches!(rejected, Err(AgentError::Store(_))),
        "{rejected:?}"
    );
    assert_eq!(env.agent.active_message_id(env.session_id), None);
    assert_eq!(
        env.sessions.list_sessions(),
        listed,
        "the session list is unchanged"
    );
    let tree = env.agent.list_messages(env.session_id).await?;
    assert!(
        tree.messages.is_empty(),
        "the session is unchanged: {tree:?}"
    );
    assert!(
        logged_messages(&env.sessions, env.session_id)
            .await?
            .is_empty(),
        "nothing reached the log"
    );
    let next = env.run(env.request()).await?;
    assert!(
        matches!(
            next.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnDone)
        ),
        "the session takes the next turn once the log is writable: {next:?}"
    );
    Ok(())
}

#[derive(Debug)]
struct AnswersOnceReleased(Arc<Notify>);

impl Adapter for AnswersOnceReleased {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let release = Arc::clone(&self.0);
        let head = stream::iter([Ok(StreamEvent::TextDelta {
            delta: "unsaved".into(),
        })]);
        let tail = stream::once(async move {
            release.notified().await;
            Ok(StreamEvent::Done {
                stop_reason: StopReason::Stop,
                usage: None,
            })
        });
        Ok(Box::pin(head.chain(tail)))
    }
}

#[tokio::test]
async fn a_reply_that_cannot_be_saved_ends_the_run_and_the_next_load_closes_the_turn()
-> Result<(), Box<dyn Error>> {
    let release = Arc::new(Notify::new());
    let env = setup(AnswersOnceReleased(Arc::clone(&release)), false).await?;
    let log = env.session_log();
    let writable = fs::metadata(&log)?.permissions();
    env.agent.send_input(env.request()).await?;
    let started = env.sessions.list_sessions();

    let mut watch = Box::pin(watch_events(&env.agent, env.session_id, 0)?);
    let mut ended = Vec::new();
    while let Some(event) = watch.next().await {
        if matches!(event.kind, SessionEventKind::TextDelta { .. }) {
            env.agent
                .send_input(SendInputRequest {
                    content: "queued".to_owned(),
                    delivery: InputDelivery::FollowUp,
                    ..env.request()
                })
                .await?;
            let mut read_only = writable.clone();
            read_only.set_readonly(true);
            fs::set_permissions(&log, read_only)?;
            ended.clear();
            release.notify_one();
        } else {
            ended.push(event.kind);
        }
    }

    assert!(
        matches!(
            ended.as_slice(),
            [
                SessionEventKind::QueueUpdated { items: queued },
                SessionEventKind::QueueUpdated { items: cleared },
                SessionEventKind::TurnError { failure },
            ] if queued.len() == 1
                && cleared.is_empty()
                && failure.reason == FailureReason::Internal
                && failure.detail.starts_with("store error:")
        ),
        "nothing settles and the queued input does not start: {ended:?}"
    );
    assert_eq!(
        env.sessions.list_sessions(),
        started,
        "the session list is unchanged"
    );
    fs::set_permissions(&log, writable)?;
    let statuses: Vec<_> = logged_messages(&env.sessions, env.session_id)
        .await?
        .iter()
        .map(|message| message.status)
        .collect();
    assert_eq!(statuses, [MessageStatus::Done], "only the user message");

    let reloaded = env.agent.list_messages(env.session_id).await?.messages;
    assert!(
        matches!(
            reloaded.as_slice(),
            [_, closing] if closing.status == MessageStatus::Error
                && closing
                    .failure
                    .as_ref()
                    .is_some_and(|failure| failure.reason == FailureReason::ReplyInterrupted)
        ),
        "{reloaded:?}"
    );
    Ok(())
}
