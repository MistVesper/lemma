//! Session log failures: an unwritable or missing log rejects the input and leaves the
//! session and its list entry as they were.

mod common;

use std::error::Error;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::stream;
use lemma_core::{
    Adapter, BoxEventStream, ModelError, ModelRequest, StopReason, StreamEvent, ToolCall,
};
use lemma_engine::agent::{AgentError, SessionEventKind};
use serde_json::json;

use crate::common::{logged_messages, setup};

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
