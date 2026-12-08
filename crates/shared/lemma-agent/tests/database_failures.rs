//! Every turn persistence failure emits `TurnFailed` without advancing later state.

mod common;

use std::error::Error;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use futures::stream;
use serde_json::json;
use sqlx::{AssertSqlSafe, SqlitePool};

use lemma_agent::SessionEventKind;
use lemma_core::{Message, StopReason, StreamEvent, ToolCall};
use lemma_model::{Adapter, BoxEventStream, ModelError, ModelRequest};
use lemma_session::MessageStatus;

use crate::common::setup;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    UserAppend,
    UserLeaf,
    AssistantAppend,
    AssistantLeaf,
    ToolLeaf,
    CorruptLog,
}

impl Failure {
    const ALL: [Self; 6] = [
        Self::UserAppend,
        Self::UserLeaf,
        Self::AssistantAppend,
        Self::AssistantLeaf,
        Self::ToolLeaf,
        Self::CorruptLog,
    ];

    fn uses_tools(self) -> bool {
        matches!(self, Self::ToolLeaf | Self::CorruptLog)
    }

    fn refused_leaf_update(self) -> Option<usize> {
        match self {
            Self::UserLeaf => Some(1),
            Self::AssistantLeaf => Some(2),
            Self::ToolLeaf => Some(3),
            Self::UserAppend | Self::AssistantAppend | Self::CorruptLog => None,
        }
    }
}

#[derive(Debug)]
struct Scripted {
    failure: Failure,
    log_path: Arc<Mutex<Option<PathBuf>>>,
    step: AtomicUsize,
}

impl Adapter for Scripted {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let first = self.step.fetch_add(1, Ordering::SeqCst) == 0;
        if first {
            let maybe_path = self
                .log_path
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            if let Some(path) = maybe_path {
                match self.failure {
                    Failure::AssistantAppend => {
                        let _ = fs::remove_file(path);
                    }
                    Failure::CorruptLog => {
                        if let Ok(mut file) = OpenOptions::new().append(true).open(path) {
                            let _ = file.write_all(b"corrupt\n");
                        }
                    }
                    Failure::UserAppend
                    | Failure::UserLeaf
                    | Failure::AssistantLeaf
                    | Failure::ToolLeaf => {}
                }
            }
        }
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
        let db = lemma_db::in_memory().await?;
        let log_path = Arc::new(Mutex::new(None));
        let env = setup(
            &db,
            Scripted {
                failure,
                log_path: Arc::clone(&log_path),
                step: AtomicUsize::new(0),
            },
            failure.uses_tools(),
        )
        .await?;
        *log_path.lock().unwrap_or_else(PoisonError::into_inner) = Some(env.session_log());

        if failure == Failure::UserAppend {
            fs::remove_file(env.session_log())?;
        }
        if let Some(target) = failure.refused_leaf_update() {
            install_leaf_refusal(&db, target).await?;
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
        if failure == Failure::CorruptLog {
            assert!(session.leaf_id.is_some(), "{failure:?}: step 1 leaf set");
            assert!(
                env.sessions.all_messages(env.session_id).await.is_err(),
                "{failure:?}: corrupt log fails read"
            );
            continue;
        }
        let messages = env.sessions.all_messages(env.session_id).await?;
        let roles: Vec<_> = messages.iter().map(|message| message.role()).collect();
        let leaf = messages
            .iter()
            .find(|message| Some(message.id) == session.leaf_id);
        match failure {
            Failure::UserAppend => {
                assert!(messages.is_empty(), "{failure:?}: {messages:?}");
                assert_eq!(session.leaf_id, None, "{failure:?}");
            }
            Failure::UserLeaf => {
                assert_eq!(roles, ["user"], "{failure:?}");
                assert_eq!(session.leaf_id, None, "{failure:?}");
            }
            Failure::AssistantAppend => {
                assert!(messages.is_empty(), "{failure:?}: log removed");
                assert!(session.leaf_id.is_some(), "{failure:?}: user leaf kept");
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
                } = &messages[2].body.0
                else {
                    return Err(format!("{failure:?}: expected tool result").into());
                };
                assert!(
                    started_at.is_some() && finished_at.is_some(),
                    "{failure:?}: tool result carries timestamps"
                );
                assert_eq!(leaf.map(|m| m.role()), Some("assistant"), "{failure:?}");
            }
            Failure::CorruptLog => unreachable!(),
        }
    }
    Ok(())
}
