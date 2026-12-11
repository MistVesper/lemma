//! Model stream events folded into ordered content blocks with 0-based block indices.

mod common;

use std::error::Error;
use std::sync::{Mutex, PoisonError};

use futures::stream;
use serde_json::json;
use sqlx::SqlitePool;

use lemma_agent::{SessionEvent, SessionEventKind};
use lemma_core::{
    ContentBlock, StopReason, StreamEvent, TextContent, ThinkingContent, ThinkingReplay, ToolCall,
    WebSearchContent, WebSearchSource,
};
use lemma_model::{Adapter, BoxEventStream, ModelError, ModelRequest};
use lemma_session::{Message as StoredMessage, MessageStatus};

use crate::common::setup;

#[derive(Debug)]
struct Scripted(Vec<Result<StreamEvent, String>>);

impl Adapter for Scripted {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let events: Vec<_> = self
            .0
            .iter()
            .cloned()
            .map(|event| event.map_err(ModelError::new))
            .collect();
        Ok(Box::pin(stream::iter(events)))
    }
}

#[derive(Debug)]
struct Steps(Mutex<Vec<Vec<StreamEvent>>>);

impl Adapter for Steps {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let events = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(0);
        Ok(Box::pin(stream::iter(events.into_iter().map(Ok))))
    }
}

async fn answer(
    db: &SqlitePool,
    events: Vec<Result<StreamEvent, String>>,
) -> Result<(Vec<SessionEvent>, StoredMessage), Box<dyn Error>> {
    let env = setup(db, Scripted(events), false).await?;
    let turn_events = env.run(env.request()).await?;
    let answer = env
        .sessions
        .all_messages(env.session_id)
        .await?
        .pop()
        .ok_or("the session has no messages")?;
    Ok((turn_events, answer))
}

fn text(text: &str) -> ContentBlock {
    ContentBlock::Text(TextContent {
        text: text.to_owned(),
    })
}

fn encrypted_replay() -> ThinkingReplay {
    ThinkingReplay::OpenAiResponses {
        id: "rs_1".into(),
        encrypted_content: Some("enc_1".into()),
    }
}

fn source(url: &str) -> WebSearchSource {
    WebSearchSource {
        title: url.to_owned(),
        url: url.to_owned(),
        snippet: String::new(),
    }
}

#[tokio::test]
async fn interleaved_blocks_and_parallel_tool_calls_preserve_exact_order_and_indices()
-> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let call1 = ToolCall {
        id: "call-1".into(),
        name: "read_file".into(),
        arguments: json!({ "path": "a.txt" }),
        replay: None,
    };
    let call2 = ToolCall {
        id: "call-2".into(),
        name: "read_file".into(),
        arguments: json!({ "path": "b.txt" }),
        replay: None,
    };
    let sig1 = ThinkingReplay::Anthropic {
        signature: "sig-1".into(),
    };
    let events = vec![
        Ok(StreamEvent::ThinkingStart),
        Ok(StreamEvent::ThinkingDelta {
            delta: "plan".into(),
        }),
        Ok(StreamEvent::ThinkingEnd {
            replay: Some(sig1.clone()),
        }),
        Ok(StreamEvent::TextStart),
        Ok(StreamEvent::TextDelta {
            delta: "intro".into(),
        }),
        Ok(StreamEvent::TextEnd),
        Ok(StreamEvent::ToolCallStart {
            id: "call-1".into(),
            name: "read_file".into(),
        }),
        Ok(StreamEvent::ToolCallDelta {
            delta: "{\"path\":".into(),
        }),
        Ok(StreamEvent::ToolCallStart {
            id: "call-2".into(),
            name: "read_file".into(),
        }),
        Ok(StreamEvent::ToolCallEnd {
            call: call1.clone(),
        }),
        Ok(StreamEvent::ToolCallEnd {
            call: call2.clone(),
        }),
        Ok(StreamEvent::ThinkingDelta {
            delta: "wrap".into(),
        }),
        Ok(StreamEvent::TextDelta {
            delta: "outro".into(),
        }),
        Ok(StreamEvent::Done {
            stop_reason: StopReason::ToolUse,
            usage: None,
        }),
    ];

    let (turn_events, answer) = answer(&db, events).await?;

    let deltas: Vec<_> = turn_events
        .iter()
        .filter_map(|ev| match &ev.kind {
            SessionEventKind::ThinkingDelta {
                block_index,
                content,
            } => Some((true, *block_index, content.as_str())),
            SessionEventKind::TextDelta {
                block_index,
                content,
            } => Some((false, *block_index, content.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(
        deltas,
        [
            (true, 0, "plan"),
            (false, 1, "intro"),
            (true, 4, "wrap"),
            (false, 5, "outro"),
        ],
        "0-based block indices match stored ContentBlock slots"
    );
    assert!(
        matches!(
            turn_events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnDone)
        ),
        "{turn_events:?}"
    );
    let blocks = answer.body.0.content();
    assert_eq!(blocks.len(), 6, "6 ordered blocks: {blocks:?}");
    assert!(
        matches!(
            &blocks[0],
            ContentBlock::Thinking(ThinkingContent { thinking, replay, .. })
                if thinking == "plan" && replay.as_ref() == Some(&sig1)
        ),
        "block 0 thinking"
    );
    assert_eq!(blocks[1], text("intro"), "block 1 text");
    assert_eq!(blocks[2], ContentBlock::ToolCall(call1), "block 2 call-1");
    assert_eq!(blocks[3], ContentBlock::ToolCall(call2), "block 3 call-2");
    assert!(
        matches!(
            &blocks[4],
            ContentBlock::Thinking(ThinkingContent { thinking, .. }) if thinking == "wrap"
        ),
        "block 4 thinking"
    );
    assert_eq!(blocks[5], text("outro"), "block 5 text");
    Ok(())
}

#[tokio::test]
async fn a_fragment_outside_an_open_tool_call_leaves_the_text_intact() -> Result<(), Box<dyn Error>>
{
    let db = lemma_db::in_memory().await?;
    let events = vec![
        Ok(StreamEvent::TextDelta { delta: "Hi".into() }),
        Ok(StreamEvent::ToolCallDelta {
            delta: "{\"path\":".into(),
        }),
        Ok(StreamEvent::TextDelta {
            delta: " there".into(),
        }),
        Ok(StreamEvent::Done {
            stop_reason: StopReason::Stop,
            usage: None,
        }),
    ];

    let (turn_events, answer) = answer(&db, events).await?;

    assert!(
        matches!(
            turn_events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnDone)
        ),
        "{turn_events:?}"
    );
    assert_eq!(answer.body.0.content(), [text("Hi there")], "content");
    Ok(())
}

#[tokio::test]
async fn a_stream_failing_midway_keeps_the_partial_answer_as_an_error() -> Result<(), Box<dyn Error>>
{
    let db = lemma_db::in_memory().await?;
    let events = vec![
        Ok(StreamEvent::TextDelta { delta: "Hi".into() }),
        Err("connection reset".to_owned()),
    ];

    let (turn_events, answer) = answer(&db, events).await?;

    assert!(
        matches!(
            turn_events.last().map(|ev| &ev.kind),
            Some(SessionEventKind::TurnError { message }) if message == "connection reset"
        ),
        "{turn_events:?}"
    );
    assert_eq!(answer.status, MessageStatus::Error, "status");
    assert_eq!(answer.error.as_deref(), Some("connection reset"), "error");
    assert_eq!(answer.body.0.content(), [text("Hi")], "partial answer");
    Ok(())
}

#[tokio::test]
async fn opaque_encrypted_thinking_stays_persisted_without_shifting_visible_indices()
-> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let encrypted = encrypted_replay();
    let events = vec![
        Ok(StreamEvent::ThinkingStart),
        Ok(StreamEvent::ThinkingEnd {
            replay: Some(encrypted.clone()),
        }),
        Ok(StreamEvent::TextDelta { delta: "Hi".into() }),
        Ok(StreamEvent::Done {
            stop_reason: StopReason::Stop,
            usage: None,
        }),
    ];

    let (turn_events, answer) = answer(&db, events).await?;

    let text_indices: Vec<_> = turn_events
        .iter()
        .filter_map(|ev| match &ev.kind {
            SessionEventKind::TextDelta { block_index, .. } => Some(*block_index),
            _ => None,
        })
        .collect();
    assert_eq!(text_indices, [0], "visible text starts at index 0");
    let blocks = answer.body.0.content();
    assert_eq!(blocks.len(), 2, "persisted blocks: {blocks:?}");
    assert!(
        matches!(
            &blocks[0],
            ContentBlock::Thinking(ThinkingContent { thinking, replay, .. })
                if thinking.is_empty() && replay.as_ref() == Some(&encrypted)
        ),
        "encrypted replay block preserved"
    );
    assert_eq!(blocks[1], text("Hi"), "text block preserved");
    Ok(())
}

#[tokio::test]
async fn opaque_thinking_before_a_tool_call_keeps_the_call_at_index_zero()
-> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let steps = Steps(Mutex::new(vec![
        vec![
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingEnd {
                replay: Some(encrypted_replay()),
            },
            StreamEvent::ToolCallEnd {
                call: ToolCall {
                    id: "call-1".into(),
                    name: "missing_tool".into(),
                    arguments: json!({}),
                    replay: None,
                },
            },
            StreamEvent::Done {
                stop_reason: StopReason::ToolUse,
                usage: None,
            },
        ],
        vec![
            StreamEvent::TextDelta {
                delta: "done".into(),
            },
            StreamEvent::Done {
                stop_reason: StopReason::Stop,
                usage: None,
            },
        ],
    ]));
    let env = setup(&db, steps, true).await?;

    let turn_events = env.run(env.request()).await?;

    let started: Vec<_> = turn_events
        .iter()
        .filter_map(|ev| match &ev.kind {
            SessionEventKind::ToolCallStarted {
                block_index,
                call_id,
                ..
            } => Some((*block_index, call_id.as_str())),
            _ => None,
        })
        .collect();
    assert_eq!(started, [(0, "call-1")]);
    Ok(())
}

#[tokio::test]
async fn repeated_and_unannounced_web_searches_settle_into_one_block_each()
-> Result<(), Box<dyn Error>> {
    let db = lemma_db::in_memory().await?;
    let events = vec![
        Ok(StreamEvent::ThinkingStart),
        Ok(StreamEvent::ThinkingEnd {
            replay: Some(encrypted_replay()),
        }),
        Ok(StreamEvent::WebSearchStart {
            id: "ws_1".into(),
            query: String::new(),
        }),
        Ok(StreamEvent::WebSearchStart {
            id: "ws_1".into(),
            query: "rust".into(),
        }),
        Ok(StreamEvent::WebSearchStart {
            id: "ws_1".into(),
            query: String::new(),
        }),
        Ok(StreamEvent::WebSearchEnd {
            search: WebSearchContent {
                id: "ws_1".into(),
                query: String::new(),
                sources: vec![source("https://a.example"), source("https://a.example")],
            },
        }),
        Ok(StreamEvent::WebSearchEnd {
            search: WebSearchContent {
                id: "ws_2".into(),
                query: "docs".into(),
                sources: vec![source("https://b.example")],
            },
        }),
        Ok(StreamEvent::TextDelta { delta: "Hi".into() }),
        Ok(StreamEvent::Done {
            stop_reason: StopReason::Stop,
            usage: None,
        }),
    ];

    let (turn_events, answer) = answer(&db, events).await?;

    let searches: Vec<_> = turn_events
        .iter()
        .filter_map(|ev| match &ev.kind {
            SessionEventKind::WebSearchStarted {
                block_index,
                id,
                query,
            } => Some(format!("started:{block_index}:{id}:{query}")),
            SessionEventKind::WebSearchFinished { id, query, sources } => {
                Some(format!("finished:{id}:{query}:{}", sources.len()))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        searches,
        [
            "started:0:ws_1:",
            "started:0:ws_1:rust",
            "started:0:ws_1:rust",
            "finished:ws_1:rust:1",
            "finished:ws_2:docs:1",
        ]
    );
    assert_eq!(
        &answer.body.0.content()[1..],
        [
            ContentBlock::WebSearch(WebSearchContent {
                id: "ws_1".into(),
                query: "rust".into(),
                sources: vec![source("https://a.example")],
            }),
            ContentBlock::WebSearch(WebSearchContent {
                id: "ws_2".into(),
                query: "docs".into(),
                sources: vec![source("https://b.example")],
            }),
            text("Hi"),
        ]
    );
    Ok(())
}
