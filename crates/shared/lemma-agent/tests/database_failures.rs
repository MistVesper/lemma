//! Every turn persistence failure emits `TurnFailed` without advancing later state.

mod common;

use std::error::Error;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::{StreamExt, stream};
use serde_json::json;
use sqlx::{AssertSqlSafe, SqlitePool};

use lemma_agent::TurnEvent;
use lemma_core::{StopReason, StreamEvent, ToolCall};
use lemma_model::{Adapter, BoxEventStream, ModelError, ModelRequest};
use lemma_session::MessageStatus;

use crate::common::setup;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Failure {
    UserInsert,
    UserLeaf,
    LastModel,
    CorruptMessages,
    AssistantInsert,
    AssistantSettle,
    ToolSettle,
    ToolInsert,
    ToolLeaf,
}

impl Failure {
    const ALL: [Self; 9] = [
        Self::UserInsert,
        Self::UserLeaf,
        Self::LastModel,
        Self::CorruptMessages,
        Self::AssistantInsert,
        Self::AssistantSettle,
        Self::ToolSettle,
        Self::ToolInsert,
        Self::ToolLeaf,
    ];

    fn trigger_sql(self) -> String {
        let user = "json_extract(NEW.body, '$.role') = 'user'";
        let tool = "json_extract(NEW.body, '$.role') = 'tool_result'";
        let user_leaf = "EXISTS (SELECT 1 FROM messages WHERE id = NEW.leaf_id AND json_extract(body, '$.role') = 'user')";
        let tool_leaf = "EXISTS (SELECT 1 FROM messages WHERE id = NEW.leaf_id AND json_extract(body, '$.role') = 'tool_result')";
        let settled = "OLD.status = 'streaming' AND NEW.status = 'done'";
        let tool_settled = "EXISTS (SELECT 1 FROM json_each(NEW.body, '$.content') WHERE json_extract(value, '$.type') = 'tool_call' AND json_extract(value, '$.finished_at') IS NOT NULL)";
        match self {
            Self::UserInsert => refuse("messages", "INSERT", user),
            Self::UserLeaf => refuse("sessions", "UPDATE OF leaf_id", user_leaf),
            Self::LastModel => refuse("sessions", "UPDATE OF last_model", "TRUE"),
            Self::CorruptMessages => {
                "CREATE TRIGGER corrupt_after_last_model AFTER UPDATE OF last_model ON sessions \
                 BEGIN UPDATE messages SET status = 'corrupt' WHERE session_id = NEW.id; END"
                    .to_owned()
            }
            Self::AssistantInsert => refuse("messages", "INSERT", "NEW.status = 'streaming'"),
            Self::AssistantSettle => refuse("messages", "UPDATE", settled),
            Self::ToolSettle => refuse("messages", "UPDATE", tool_settled),
            Self::ToolInsert => refuse("messages", "INSERT", tool),
            Self::ToolLeaf => refuse("sessions", "UPDATE OF leaf_id", tool_leaf),
        }
    }

    fn uses_tools(self) -> bool {
        matches!(self, Self::ToolSettle | Self::ToolInsert | Self::ToolLeaf)
    }
}

fn refuse(table: &str, event: &str, when: &str) -> String {
    format!(
        "CREATE TRIGGER refuse_turn_write BEFORE {event} ON {table} WHEN {when} \
         BEGIN SELECT RAISE(ABORT, 'turn write refused'); END"
    )
}

#[derive(Debug)]
struct Scripted {
    tools: bool,
    step: AtomicUsize,
}

impl Adapter for Scripted {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let first = self.step.fetch_add(1, Ordering::SeqCst) == 0;
        let events = if self.tools && first {
            vec![
                Ok(StreamEvent::ToolCallEnd {
                    call: ToolCall {
                        id: "call-1".into(),
                        name: "missing_tool".into(),
                        arguments: json!({}),
                        started_at: None,
                        finished_at: None,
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

async fn install(db: &SqlitePool, failure: Failure) -> Result<(), Box<dyn Error>> {
    sqlx::raw_sql(AssertSqlSafe(failure.trigger_sql()))
        .execute(db)
        .await?;
    Ok(())
}

#[tokio::test]
async fn persistence_failures_end_the_turn_at_the_failed_statement() -> Result<(), Box<dyn Error>> {
    for failure in Failure::ALL {
        let db = lemma_db::in_memory().await?;
        let env = setup(
            &db,
            Scripted {
                tools: failure.uses_tools(),
                step: AtomicUsize::new(0),
            },
            failure.uses_tools(),
        )
        .await?;
        install(&db, failure).await?;

        let events: Vec<_> = env.agent.start(env.request()).await?.collect().await;
        let Some(TurnEvent::TurnFailed { message: cause, .. }) = events.last() else {
            return Err(format!("{failure:?}: expected TurnFailed, got {events:?}").into());
        };
        let expected = if failure == Failure::CorruptMessages {
            "corrupt"
        } else {
            "turn write refused"
        };
        assert!(cause.contains(expected), "{failure:?}: {cause}");

        let session = env
            .sessions
            .find(env.session_id)
            .await?
            .ok_or("session disappeared")?;
        if failure == Failure::CorruptMessages {
            assert!(session.leaf_id.is_some(), "{failure:?}");
            assert!(session.last_model.is_some(), "{failure:?}");
            continue;
        }
        let messages = env.sessions.all_messages(env.session_id).await?;
        let roles: Vec<_> = messages.iter().map(|message| message.role()).collect();
        let leaf = messages
            .iter()
            .find(|message| Some(message.id) == session.leaf_id);
        match failure {
            Failure::UserInsert => {
                assert!(messages.is_empty(), "{failure:?}: {messages:?}");
                assert_eq!(session.leaf_id, None, "{failure:?}");
            }
            Failure::UserLeaf => {
                assert_eq!(roles, ["user"], "{failure:?}");
                assert_eq!(session.leaf_id, None, "{failure:?}");
            }
            Failure::LastModel | Failure::AssistantInsert => {
                assert_eq!(roles, ["user"], "{failure:?}");
                assert_eq!(leaf.map(|m| m.role()), Some("user"), "{failure:?}");
            }
            Failure::AssistantSettle => {
                assert_eq!(roles, ["user", "assistant"], "{failure:?}");
                assert_eq!(messages[1].status, MessageStatus::Streaming, "{failure:?}");
                assert_eq!(leaf.map(|m| m.role()), Some("assistant"), "{failure:?}");
            }
            Failure::ToolSettle => {
                assert_eq!(roles, ["user", "assistant"], "{failure:?}");
                assert_eq!(messages[1].status, MessageStatus::Done, "{failure:?}");
                assert!(
                    messages[1]
                        .body
                        .0
                        .tool_calls()
                        .all(|call| call.finished_at.is_none()),
                    "{failure:?}"
                );
            }
            Failure::ToolInsert | Failure::ToolLeaf => {
                let expected_len = if failure == Failure::ToolInsert { 2 } else { 3 };
                assert_eq!(messages.len(), expected_len, "{failure:?}: {roles:?}");
                assert!(
                    messages[1]
                        .body
                        .0
                        .tool_calls()
                        .all(|call| call.finished_at.is_some()),
                    "{failure:?}"
                );
                assert_eq!(leaf.map(|m| m.role()), Some("assistant"), "{failure:?}");
            }
            Failure::CorruptMessages => unreachable!(),
        }
    }
    Ok(())
}
