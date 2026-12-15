//! Persistence failures: an unwritable log ends the turn with a store error,
//! a missing log fails the input upfront, and session index failures leave
//! turns running from the log, which startup `sync_index` uses to repair the index.

mod common;

use std::error::Error;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::stream;
use lemma_core::{
    Adapter, BoxEventStream, ModelError, ModelRequest, StopReason, StreamEvent, ToolCall,
};
use lemma_engine::agent::{AgentError, SessionEventKind};
use lemma_store::db;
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
    let db = db::in_memory().await?;
    let env = setup(&db, ToolThenText::default(), true).await?;
    fs::remove_file(env.session_log())?;

    let result = env.agent.send_input(env.request()).await;

    assert!(
        matches!(result, Err(AgentError::Store(_))),
        "missing jsonl rejected synchronously on send_input: {result:?}"
    );
    Ok(())
}

#[tokio::test]
async fn an_unwritable_log_ends_the_turn_with_a_store_error_and_the_session_recovers()
-> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let env = setup(&db, ToolThenText::default(), true).await?;
    let log = env.session_log();
    let writable = fs::metadata(&log)?.permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    fs::set_permissions(&log, read_only)?;

    let events = env.run(env.request()).await?;
    fs::set_permissions(&log, writable)?;

    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnError { message }) if message.starts_with("store error:")
        ),
        "{events:?}"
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

#[tokio::test]
async fn refused_index_writes_leave_the_turn_running_and_startup_repairs_the_index()
-> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let env = setup(&db, ToolThenText::default(), true).await?;
    sqlx::raw_sql(
        "CREATE TRIGGER refuse_index_write BEFORE UPDATE ON session_index
         BEGIN
             SELECT RAISE(ABORT, 'index write refused');
         END;",
    )
    .execute(db.pool())
    .await?;

    let events = env.run(env.request()).await?;

    assert!(
        matches!(
            events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnDone)
        ),
        "{events:?}"
    );
    let messages = logged_messages(&env.sessions, env.session_id).await?;
    let roles: Vec<_> = messages.iter().map(|message| message.role()).collect();
    assert_eq!(roles, ["user", "assistant", "tool", "assistant"]);
    let leaf = messages.last().map(|message| message.id);
    let tree = env.agent.list_messages(env.session_id).await?;
    assert_eq!(tree.leaf_id, leaf, "the loaded tree follows the log");
    assert_eq!(
        tree.messages, messages,
        "the loaded tree holds what the log holds"
    );
    let stale = env
        .sessions
        .find(env.session_id)
        .await?
        .ok_or("index row missing")?;
    assert_eq!(stale.leaf_id, None, "the refused index keeps its old leaf");

    sqlx::query("DROP TRIGGER refuse_index_write")
        .execute(db.pool())
        .await?;
    env.sessions.sync_index().await?;
    let repaired = env
        .sessions
        .find(env.session_id)
        .await?
        .ok_or("index row missing")?;
    assert_eq!(
        repaired.leaf_id, leaf,
        "startup sync rebuilds the index from the log"
    );

    let next = env.run(env.request()).await?;
    assert!(
        matches!(
            next.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnDone)
        ),
        "the session takes the next turn: {next:?}"
    );
    Ok(())
}
