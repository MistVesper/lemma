//! Sessions in memory: loading closes an interrupted turn, and a session's tree, log file,
//! and events are freed once no run, watcher, or call holds them.

mod common;

use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use chrono::Utc;
use futures::{Stream, StreamExt, stream};
use lemma_core::{
    Adapter, BoxEventStream, ContentBlock, Failure, FailureReason, Message, ModelError,
    ModelRequest, StopReason, StreamEvent, TextContent, ToolCall,
};
use lemma_engine::agent::{
    SendInputRequest, SessionEvent, SessionEventKind, SessionStatusSnapshot, TurnOutcome,
    WatchFrame,
};
use lemma_store::session::{Message as StoredMessage, MessageStatus};
use serde_json::Map;
use tokio::sync::Notify;
use tokio::{task, time};
use uuid::Uuid;

use crate::common::{TestEnv, append_logged, logged_messages, setup, watch_events};

#[derive(Debug, Default)]
struct Answers {
    requests: Arc<AtomicUsize>,
}

impl Adapter for Answers {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.requests.fetch_add(1, Ordering::SeqCst);
        Ok(Box::pin(stream::iter(answer("done"))))
    }
}

#[derive(Debug)]
struct AnswersOnceReleased(Arc<Notify>);

impl Adapter for AnswersOnceReleased {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.0.notified().await;
        Ok(Box::pin(stream::iter(answer("released"))))
    }
}

#[derive(Debug)]
struct Bursts;

impl Adapter for Bursts {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Ok(Box::pin(stream::unfold(0_u8, |part| async move {
            match part {
                0..=5 => task::yield_now().await,
                6 => time::sleep(Duration::from_millis(80)).await,
                7 => {
                    let done = StreamEvent::Done {
                        stop_reason: StopReason::Stop,
                        usage: None,
                    };
                    return Some((Ok(done), 8));
                }
                _ => return None,
            }
            let delta = format!("w{part} ");
            Some((Ok(StreamEvent::TextDelta { delta }), part + 1))
        })))
    }
}

fn answer(text: &str) -> [Result<StreamEvent, ModelError>; 2] {
    [
        Ok(StreamEvent::TextDelta {
            delta: text.to_owned(),
        }),
        Ok(StreamEvent::Done {
            stop_reason: StopReason::Stop,
            usage: None,
        }),
    ]
}

fn message(env_session: Uuid, parent_id: Option<Uuid>, body: Message) -> StoredMessage {
    StoredMessage {
        id: Uuid::new_v4(),
        session_id: env_session,
        parent_id,
        body,
        status: MessageStatus::Done,
        failure: None,
        provider_id: None,
        model: None,
        api_format: None,
        label: None,
        created_at: Utc::now(),
    }
}

fn text(text: &str) -> Vec<ContentBlock> {
    vec![ContentBlock::Text(TextContent {
        text: text.to_owned(),
    })]
}

fn is_final_reset(frames: &[WatchFrame], outcome: Option<&TurnOutcome>) -> bool {
    matches!(
        frames,
        [frame] if frame.reset && frame.events.is_empty() && frame.last_outcome.as_ref() == outcome
    )
}

fn is_whole_run(events: &[SessionEvent]) -> bool {
    matches!(
        (
            events.first().map(|ev| &ev.kind),
            events.last().map(|ev| &ev.kind)
        ),
        (
            Some(SessionEventKind::TurnStarted { .. }),
            Some(SessionEventKind::TurnDone)
        )
    )
}

async fn until_idle(statuses: &mut (impl Stream<Item = Vec<SessionStatusSnapshot>> + Unpin)) {
    while statuses
        .next()
        .await
        .is_some_and(|changed| changed.iter().any(|status| status.last_outcome.is_none()))
    {}
}

async fn replay<A: Adapter + 'static>(env: &TestEnv<A>) -> Result<Vec<WatchFrame>, Box<dyn Error>> {
    Ok(env
        .agent
        .watch_session_frames(env.session_id, 0, 0)?
        .collect()
        .await)
}

#[tokio::test]
async fn loading_an_interrupted_turn_closes_it_without_calling_the_model()
-> Result<(), Box<dyn Error>> {
    let requests = Arc::new(AtomicUsize::new(0));
    let adapter = Answers {
        requests: Arc::clone(&requests),
    };
    let env = setup(adapter, false).await?;
    let user = message(
        env.session_id,
        None,
        Message::User {
            content: text("crashed turn"),
        },
    );
    append_logged(&env.sessions, &[&user]).await?;

    let loaded = env.agent.list_messages(env.session_id).await?;

    assert_eq!(loaded.messages.len(), 2, "{loaded:?}");
    let closing = &loaded.messages[1];
    assert_eq!(closing.parent_id, Some(user.id));
    assert_eq!(closing.status, MessageStatus::Error);
    assert_eq!(
        closing.failure,
        Some(Failure::new(
            FailureReason::ReplyInterrupted,
            "the engine stopped before the turn finished".to_owned()
        ))
    );
    assert_eq!(
        logged_messages(&env.sessions, env.session_id).await?.len(),
        2,
        "the closing reply is saved"
    );
    assert_eq!(
        env.agent.active_message_id(env.session_id),
        None,
        "no run starts"
    );
    assert!(
        is_final_reset(&replay(&env).await?, None),
        "loading emits no events"
    );
    assert_eq!(requests.load(Ordering::SeqCst), 0, "no model request");
    Ok(())
}

#[tokio::test]
async fn an_unwatched_run_replays_in_full_to_its_first_watcher_only() -> Result<(), Box<dyn Error>>
{
    let env = setup(Answers::default(), false).await?;
    let mut statuses = Box::pin(env.agent.watch_session_statuses());
    env.agent.send_input(env.request()).await?;
    until_idle(&mut statuses).await;

    let first: Vec<_> = watch_events(&env.agent, env.session_id, 0)?.collect().await;
    let second = replay(&env).await?;

    assert!(is_whole_run(&first), "{first:?}");
    assert!(
        is_final_reset(&second, Some(&TurnOutcome::Done)),
        "{second:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_new_run_replaces_an_unwatched_one() -> Result<(), Box<dyn Error>> {
    let env = setup(Answers::default(), false).await?;
    let mut statuses = Box::pin(env.agent.watch_session_statuses());
    env.agent.send_input(env.request()).await?;
    until_idle(&mut statuses).await;
    let second = env
        .agent
        .send_input(SendInputRequest {
            content: "again".to_owned(),
            ..env.request()
        })
        .await?;

    let events: Vec<_> = watch_events(&env.agent, env.session_id, 0)?.collect().await;

    assert!(is_whole_run(&events), "{events:?}");
    let started: Vec<_> = events
        .iter()
        .filter_map(|ev| match &ev.kind {
            SessionEventKind::TurnStarted { message_id, .. } => Some(*message_id),
            _ => None,
        })
        .collect();
    assert_eq!(started, [second.message_id]);
    Ok(())
}

#[tokio::test]
async fn a_run_whose_watcher_left_early_is_freed_when_it_finishes() -> Result<(), Box<dyn Error>> {
    let release = Arc::new(Notify::new());
    let env = setup(AnswersOnceReleased(Arc::clone(&release)), false).await?;
    let mut statuses = Box::pin(env.agent.watch_session_statuses());
    env.agent.send_input(env.request()).await?;
    let mut watch = Box::pin(watch_events(&env.agent, env.session_id, 0)?);
    assert!(watch.next().await.is_some());
    drop(watch);

    release.notify_one();
    until_idle(&mut statuses).await;

    assert!(is_final_reset(
        &replay(&env).await?,
        Some(&TurnOutcome::Done)
    ));
    Ok(())
}

#[tokio::test]
async fn an_idle_unwatched_session_reads_its_log_again() -> Result<(), Box<dyn Error>> {
    let env = setup(Answers::default(), false).await?;
    env.run(env.request()).await?;
    let leaf = env.agent.list_messages(env.session_id).await?.leaf_id;
    let elsewhere = message(
        env.session_id,
        leaf,
        Message::Assistant {
            content: text("written while the session was not in memory"),
            stop_reason: StopReason::Stop,
            usage: None,
        },
    );
    append_logged(&env.sessions, &[&elsewhere]).await?;

    let reloaded = env.agent.list_messages(env.session_id).await?;

    assert_eq!(reloaded.leaf_id, Some(elsewhere.id), "{reloaded:?}");
    Ok(())
}

#[tokio::test]
async fn adjacent_deltas_reach_a_watcher_merged_and_shutdown_ends_every_watch()
-> Result<(), Box<dyn Error>> {
    let env = setup(Bursts, false).await?;
    env.agent.send_input(env.request()).await?;

    let frames = replay(&env).await?;
    let deltas: Vec<&str> = frames
        .iter()
        .flat_map(|frame| &frame.events)
        .filter_map(|ev| match &ev.kind {
            SessionEventKind::TextDelta { content, .. } => Some(content.as_str()),
            _ => None,
        })
        .collect();

    assert!(
        frames
            .iter()
            .all(|frame| (1..1 << 53).contains(&frame.epoch)),
        "{frames:?}"
    );
    assert!(deltas.len() < 7, "{deltas:?}");
    assert_eq!(deltas.concat(), "w0 w1 w2 w3 w4 w5 w6 ");

    env.agent.shutdown();
    let after_shutdown = replay(&env).await?;
    assert!(after_shutdown.is_empty(), "{after_shutdown:?}");
    Ok(())
}

#[tokio::test]
async fn a_tool_result_selected_as_a_branch_point_is_not_closed_on_load()
-> Result<(), Box<dyn Error>> {
    let env = setup(Answers::default(), false).await?;
    let user = |parent_id| {
        let content = text("question");
        message(env.session_id, parent_id, Message::User { content })
    };
    let first = user(None);
    let step = message(
        env.session_id,
        Some(first.id),
        Message::Assistant {
            content: vec![ContentBlock::ToolCall(ToolCall::new(
                "c1",
                "bash",
                Map::new(),
            ))],
            stop_reason: StopReason::ToolUse,
            usage: None,
        },
    );
    let result = message(
        env.session_id,
        Some(step.id),
        Message::ToolResult {
            tool_call_id: "c1".to_owned(),
            tool_name: "bash".to_owned(),
            content: text("ok"),
            is_error: false,
            details: None,
            started_at: None,
            finished_at: None,
        },
    );
    let steer = user(Some(result.id));
    let reply = message(
        env.session_id,
        Some(steer.id),
        Message::Assistant {
            content: text("steered"),
            stop_reason: StopReason::Stop,
            usage: None,
        },
    );
    append_logged(&env.sessions, &[&first, &step, &result, &steer, &reply]).await?;

    env.agent
        .set_session_leaf(env.session_id, Some(result.id))
        .await?;
    let reloaded = env.agent.list_messages(env.session_id).await?;

    assert_eq!(reloaded.leaf_id, Some(result.id));
    assert_eq!(reloaded.messages.len(), 5, "{reloaded:?}");
    Ok(())
}
