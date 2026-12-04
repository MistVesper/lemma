//! Every turn persistence failure is returned without advancing later state.

use std::error::Error;

use lemma_engine::agent::{LoopError, TurnEvent};
use lemma_engine::model::StopReason;
use lemma_engine::session::Message as StoredMessage;
use lemma_engine::tool::CancelToken;
use serde_json::json;
use sqlx::AssertSqlSafe;
use tokio::runtime::Handle;
use tokio::task;
use uuid::Uuid;

use super::common::{Fixture, Script, done, text, tool_end};

const USER: &str = "json_extract(NEW.body, '$.role') = 'user'";
const TOOL: &str = "json_extract(NEW.body, '$.role') = 'tool_result'";
const USER_LEAF: &str =
    "EXISTS (SELECT 1 FROM messages WHERE id = NEW.leaf_id AND json_extract(body, '$.role') = 'user')";
const TOOL_LEAF: &str =
    "EXISTS (SELECT 1 FROM messages WHERE id = NEW.leaf_id AND json_extract(body, '$.role') = 'tool_result')";
const SETTLED: &str = "OLD.status = 'streaming' AND NEW.status = 'done'";
const TOOL_SETTLED: &str = "EXISTS (SELECT 1 FROM json_each(NEW.body, '$.content') WHERE \
    json_extract(value, '$.type') = 'tool_call' AND json_extract(value, '$.finished_at') IS NOT NULL)";

/// Each write a trigger refuses: its table, event, and condition, whether the first step calls a tool, and the
/// state the turn leaves behind.
const CASES: [(&str, &str, &str, bool, &str); 8] = [
    ("messages", "INSERT", USER, false, "leaf none"),
    ("sessions", "UPDATE OF leaf_id", USER_LEAF, false, "user, leaf none"),
    ("sessions", "UPDATE OF last_model", "TRUE", false, "user, leaf user"),
    ("messages", "INSERT", "NEW.status = 'streaming'", false, "user, leaf user"),
    ("messages", "UPDATE", SETTLED, false, "user, assistant(Streaming), leaf assistant"),
    ("messages", "UPDATE", TOOL_SETTLED, true, "user, assistant(Done, pending), leaf assistant"),
    ("messages", "INSERT", TOOL, true, "user, assistant(Done, ran), leaf assistant"),
    ("sessions", "UPDATE OF leaf_id", TOOL_LEAF, true, "user, assistant(Done, ran), tool, leaf assistant"),
];

#[tokio::test]
async fn persistence_failures_end_the_turn_at_the_failed_statement() -> Result<(), Box<dyn Error>> {
    for (table, event, when, tool_step, expected) in CASES {
        let fixture = Fixture::new(scripts(tool_step)).await?;
        let sql = format!(
            "CREATE TRIGGER refuse_turn_write BEFORE {event} ON {table} WHEN {when} \
             BEGIN SELECT RAISE(ABORT, 'turn write refused'); END"
        );
        sqlx::raw_sql(AssertSqlSafe(sql)).execute(&fixture.db).await?;

        let (result, _) = fixture.run(fixture.input()).await;

        let refused = matches!(&result, Err(LoopError::Store(cause)) if cause.contains("turn write refused"));
        assert!(refused, "{expected}: {result:?}");
        assert_eq!(state(&fixture.messages().await?, fixture.leaf_id().await?), expected);
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_table_dropped_mid_turn_ends_it_after_the_session_updates() -> Result<(), Box<dyn Error>> {
    let fixture = Fixture::new(scripts(false)).await?;
    let drop_messages = |event: TurnEvent| {
        if matches!(event, TurnEvent::UserAppended { .. }) {
            let query = sqlx::query("DROP TABLE messages");
            task::block_in_place(|| Handle::current().block_on(query.execute(&fixture.db))).unwrap();
        }
    };
    let input = fixture.input();
    let user_id = input.user_message_id;

    let result = fixture.agent_loop.run_turn(input, &drop_messages, &CancelToken::new()).await;

    assert!(matches!(&result, Err(LoopError::Store(cause)) if cause.contains("messages")), "{result:?}");
    let session = fixture.sessions.find(fixture.session_id).await?.ok_or("session disappeared")?;
    assert_eq!((session.leaf_id, session.last_model.is_some()), (Some(user_id), true));
    Ok(())
}

fn scripts(tool_step: bool) -> Vec<Script> {
    let answer = vec![text("done"), done(StopReason::Stop)];
    if tool_step {
        vec![vec![tool_end("call-1", "missing_tool", json!({})), done(StopReason::ToolUse)], answer]
    } else {
        vec![answer]
    }
}

/// The stored roles, an assistant message with its status and whether its tool call ran, then the leaf's role.
fn state(messages: &[StoredMessage], leaf_id: Option<Uuid>) -> String {
    let mut parts = Vec::new();
    for message in messages {
        let ran = message.body.tool_calls().next().map(|call| call.finished_at.is_some());
        parts.push(match (message.role(), ran) {
            ("assistant", None) => format!("assistant({:?})", message.status),
            ("assistant", Some(ran)) => {
                format!("assistant({:?}, {})", message.status, if ran { "ran" } else { "pending" })
            }
            (role, _) => role.to_owned(),
        });
    }
    let leaf = messages.iter().find(|message| Some(message.id) == leaf_id).map_or("none", StoredMessage::role);
    parts.push(format!("leaf {leaf}"));
    parts.join(", ")
}
