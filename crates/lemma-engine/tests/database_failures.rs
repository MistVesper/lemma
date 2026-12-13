//! Every turn persistence failure emits `TurnError` or fails upfront without advancing later state.

mod common;

use std::error::Error;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::stream;
use lemma_core::{
    Adapter, BoxEventStream, Message, ModelError, ModelRequest, StopReason, StreamEvent, ToolCall,
};
use lemma_engine::agent::{AgentError, SessionEventKind};
use lemma_store::db;
use lemma_store::session::MessageStatus;
use serde_json::json;
use sqlx::{AssertSqlSafe, SqlitePool};

use crate::common::setup;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    MissingLogBeforeSend,
    UserLeaf,
    AssistantLeaf,
    ToolLeaf,
}

impl Failure {
    const ALL: [Self; 4] = [
        Self::MissingLogBeforeSend,
        Self::UserLeaf,
        Self::AssistantLeaf,
        Self::ToolLeaf,
    ];

    fn uses_tools(self) -> bool {
        self == Self::ToolLeaf
    }

    fn refused_leaf_update(self) -> Option<usize> {
        match self {
            Self::UserLeaf => Some(1),
            Self::AssistantLeaf => Some(2),
            Self::ToolLeaf => Some(3),
            Self::MissingLogBeforeSend => None,
        }
    }
}

#[derive(Debug)]
struct Scripted {
    failure: Failure,
    step: AtomicUsize,
}

impl Adapter for Scripted {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let first = self.step.fetch_add(1, Ordering::SeqCst) == 0;
        let events = if self.failure.uses_tools() && first {
            vec![
                Ok(StreamEvent::ToolCallEnd {
                    call: ToolCall {
                        id: "call-1".into(),
                        name: "missing_tool".into(),
                        arguments: json!({}),
                        replay: None,
                    },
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

async fn install_leaf_refusal(db: &SqlitePool, target: usize) -> Result<(), Box<dyn Error>> {
    let sql = format!(
        "CREATE TABLE write_count (n INTEGER NOT NULL);
         INSERT INTO write_count VALUES (0);
         CREATE TRIGGER refuse_leaf_write BEFORE UPDATE OF leaf_id ON session_index
         BEGIN
             UPDATE write_count SET n = n + 1;
             SELECT CASE WHEN (SELECT n FROM write_count) = {target}
                 THEN RAISE(ABORT, 'turn write refused') END;
         END;"
    );
    sqlx::raw_sql(AssertSqlSafe(sql)).execute(db).await?;
    Ok(())
}

#[tokio::test]
async fn persistence_failures_end_the_turn_at_the_failed_statement() -> Result<(), Box<dyn Error>> {
    for failure in Failure::ALL {
        let db = db::in_memory().await?;
        let env = setup(
            &db,
            Scripted {
                failure,
                step: AtomicUsize::new(0),
            },
            failure.uses_tools(),
        )
        .await?;

        if failure == Failure::MissingLogBeforeSend {
            fs::remove_file(env.session_log())?;
            let result = env.agent.send_input(env.request()).await;
            assert!(
                matches!(result, Err(AgentError::Store(_))),
                "missing jsonl rejected synchronously on send_input: {result:?}"
            );
            continue;
        }
        if let Some(target) = failure.refused_leaf_update() {
            install_leaf_refusal(db.pool(), target).await?;
        }

        let events = env.run(env.request()).await?;
        let Some(SessionEventKind::TurnError { message: cause }) = events.last().map(|ev| &ev.kind)
        else {
            return Err(format!("{failure:?}: expected TurnError, got {events:?}").into());
        };
        assert!(
            cause.starts_with("store error:"),
            "{failure:?}: unexpected failure message {cause}"
        );

        let session = env
            .sessions
            .find(env.session_id)
            .await?
            .ok_or("session disappeared")?;
        let messages = env.sessions.all_messages(env.session_id).await?;
        let roles: Vec<_> = messages.iter().map(|message| message.role()).collect();
        let leaf = messages
            .iter()
            .find(|message| Some(message.id) == session.leaf_id);
        match failure {
            Failure::MissingLogBeforeSend => unreachable!(),
            Failure::UserLeaf => {
                assert_eq!(roles, ["user"], "{failure:?}");
                assert_eq!(session.leaf_id, None, "{failure:?}");
            }
            Failure::AssistantLeaf => {
                assert_eq!(roles, ["user", "assistant"], "{failure:?}");
                assert_eq!(messages[1].status, MessageStatus::Done, "{failure:?}");
                assert_eq!(leaf.map(|m| m.role()), Some("user"), "{failure:?}");
            }
            Failure::ToolLeaf => {
                assert_eq!(roles, ["user", "assistant", "tool"], "{failure:?}");
                let Message::ToolResult {
                    started_at,
                    finished_at,
                    ..
                } = &messages[2].body
                else {
                    return Err(format!("{failure:?}: expected tool result").into());
                };
                assert!(started_at.is_some() && finished_at.is_some());
                assert_eq!(leaf.map(|m| m.role()), Some("assistant"), "{failure:?}");
            }
        }
    }
    Ok(())
}
