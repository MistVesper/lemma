//! Requests to a model with tool calling disabled.

mod common;

use std::error::Error;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use chrono::DateTime;
use futures::stream;
use serde_json::json;
use uuid::Uuid;

use lemma_core::{Adapter, ApiFormat, BoxEventStream, ModelError, ModelRequest};
use lemma_core::{
    ContentBlock, Message, StopReason, StreamEvent, TextContent, ThinkingContent, ToolCall,
    WebSearchContent,
};
use lemma_store::db;
use lemma_store::session::{Message as StoredMessage, MessageStatus};

use crate::common::{append_logged, logged_messages, setup};

static NEXT_MILLIS: AtomicI64 = AtomicI64::new(1_700_000_000_000);

#[derive(Debug)]
struct Recorded {
    tools: usize,
    messages: Vec<Message>,
}

#[derive(Debug)]
struct RecordingAdapter(Arc<Mutex<Option<Recorded>>>);

impl Adapter for RecordingAdapter {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(Recorded {
            tools: req.tools.len(),
            messages: req.messages,
        });
        Ok(Box::pin(stream::iter([
            Ok(StreamEvent::TextDelta {
                delta: "done".to_owned(),
            }),
            Ok(StreamEvent::Done {
                stop_reason: StopReason::Stop,
                usage: None,
            }),
        ])))
    }
}

fn stored(session_id: Uuid, parent_id: Option<Uuid>, body: Message) -> StoredMessage {
    let now = DateTime::from_timestamp_millis(NEXT_MILLIS.fetch_add(1, Ordering::Relaxed))
        .unwrap_or_default();
    StoredMessage {
        id: Uuid::new_v4(),
        session_id,
        parent_id,
        body,
        status: MessageStatus::Done,
        failure: None,
        provider_id: None,
        model: None,
        api_format: None,
        label: None,
        created_at: now,
    }
}

fn call(id: &str) -> ContentBlock {
    ContentBlock::ToolCall(ToolCall::from_value(
        id,
        "read_file",
        json!({ "path": "notes.txt" }),
        None,
    ))
}

#[tokio::test]
async fn no_tool_model_receives_no_tools_or_tool_history() -> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let recorded = Arc::new(Mutex::new(None));
    let env = setup(&db, RecordingAdapter(Arc::clone(&recorded)), false).await?;

    let root = stored(
        env.session_id,
        None,
        Message::User {
            content: vec![ContentBlock::Text(TextContent {
                text: "old question".to_owned(),
            })],
        },
    );
    let mixed = stored(
        env.session_id,
        Some(root.id),
        Message::Assistant {
            content: vec![
                ContentBlock::Text(TextContent {
                    text: "kept text".to_owned(),
                }),
                ContentBlock::WebSearch(WebSearchContent {
                    id: "ws_1".to_owned(),
                    query: "notes".to_owned(),
                    sources: Vec::new(),
                }),
                call("c1"),
            ],
            stop_reason: StopReason::ToolUse,
            usage: None,
        },
    );
    let result = stored(
        env.session_id,
        Some(mixed.id),
        Message::ToolResult {
            tool_call_id: "c1".to_owned(),
            tool_name: "read_file".to_owned(),
            content: vec![ContentBlock::Text(TextContent {
                text: "old result".to_owned(),
            })],
            is_error: false,
            details: None,
            started_at: None,
            finished_at: None,
        },
    );
    let calls_only = stored(
        env.session_id,
        Some(result.id),
        Message::Assistant {
            content: vec![
                ContentBlock::Thinking(ThinkingContent {
                    thinking: "choose a tool".to_owned(),
                    replay: None,
                    started_at: None,
                    finished_at: None,
                }),
                call("c2"),
            ],
            stop_reason: StopReason::ToolUse,
            usage: None,
        },
    );
    let last_result = stored(
        env.session_id,
        Some(calls_only.id),
        Message::ToolResult {
            tool_call_id: "c2".to_owned(),
            tool_name: "read_file".to_owned(),
            content: Vec::new(),
            is_error: false,
            details: None,
            started_at: None,
            finished_at: None,
        },
    );
    append_logged(
        &env.sessions,
        &[&root, &mixed, &result, &calls_only, &last_result],
    )
    .await?;

    let _ = env.run(env.request()).await?;

    let recorded = recorded
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
        .ok_or("request not recorded")?;
    assert_eq!(recorded.tools, 0, "no tool specs");
    assert_eq!(recorded.messages.len(), 3, "tool messages stripped");
    assert_eq!(recorded.messages[0].visible_text(), "old question");
    assert_eq!(recorded.messages[1].visible_text(), "kept text");
    assert_eq!(
        recorded.messages[1].tool_calls().count(),
        0,
        "call stripped"
    );
    assert!(
        matches!(
            &recorded.messages[1],
            Message::Assistant { content, .. } if content.len() == 1
        ),
        "web search and call stripped: {:?}",
        recorded.messages[1]
    );
    assert_eq!(recorded.messages[2].visible_text(), "hello", "new user");
    let stored = logged_messages(&env.sessions, env.session_id).await?;
    assert_eq!(
        stored.len(),
        8,
        "the open turn at the tool result is closed as interrupted before the new turn"
    );
    assert_eq!(stored[5].status, MessageStatus::Error, "{:?}", stored[5]);
    assert!(
        stored[5]
            .failure
            .as_ref()
            .is_some_and(|failure| failure.detail.contains("engine stopped")),
        "{:?}",
        stored[5]
    );
    assert_eq!(
        stored[1].body.tool_calls().count(),
        1,
        "stored call remains"
    );
    assert_eq!(
        stored[3].body.tool_calls().count(),
        1,
        "empty projection remains stored"
    );
    assert_eq!(stored[7].api_format, Some(ApiFormat::OpenAiCompatible));
    Ok(())
}
