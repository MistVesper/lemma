//! Session deletion through the agent: a run is stopped first, a failed step can be
//! retried, and the directory the session worked in is kept.

mod common;

use std::error::Error;
use std::fs;
use std::sync::Arc;

use futures::stream::{self, StreamExt};
use lemma_core::{Adapter, BoxEventStream, ModelError, ModelRequest, StopReason, StreamEvent};
use lemma_engine::agent::{AgentError, SendInputRequest, SessionEventKind};
use lemma_store::session::{SessionError, SessionService};
use tokio::sync::Notify;

use crate::common::{setup, watch_events};

#[derive(Debug)]
struct Answers;

impl Adapter for Answers {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Ok(Box::pin(stream::iter([Ok(StreamEvent::Done {
            stop_reason: StopReason::Stop,
            usage: None,
        })])))
    }
}

#[derive(Debug)]
struct NeverAnswers(Arc<Notify>);

impl Adapter for NeverAnswers {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.0.notify_one();
        Ok(Box::pin(stream::pending()))
    }
}

#[tokio::test]
async fn a_failed_deletion_keeps_the_session_usable_until_it_is_repeated()
-> Result<(), Box<dyn Error>> {
    let env = setup(Answers, true).await?;
    env.run(env.request()).await?;
    let workspace = env.sessions.workspace_path(env.session_id);
    assert!(workspace.is_dir(), "the turn generated the workspace");
    env.agent.set_draft(Some(env.session_id), "unsent").await?;
    let obstacle = env.data_dir().join("drafts.json.tmp");
    fs::create_dir(&obstacle)?;

    let failed = env.agent.delete_session(env.session_id).await;

    assert!(matches!(failed, Err(SessionError::Store(_))), "{failed:?}");
    let listed: Vec<_> = env.agent.list_sessions().iter().map(|s| s.id).collect();
    assert_eq!(listed, [env.session_id], "the session stays listed");
    let events = env.run(env.request()).await?;
    assert!(
        matches!(
            events.last().map(|event| &event.kind),
            Some(SessionEventKind::TurnDone)
        ),
        "the session takes another turn: {events:?}"
    );

    fs::remove_dir(&obstacle)?;
    env.agent.delete_session(env.session_id).await?;

    assert!(workspace.is_dir(), "the workspace is kept");
    assert!(!env.session_log().exists(), "log");
    assert_eq!(env.agent.draft(Some(env.session_id)).await, "", "draft");
    assert!(env.agent.list_sessions().is_empty(), "session list");
    let late_draft = env.agent.set_draft(Some(env.session_id), "late").await;
    let late_input = env.agent.send_input(env.request()).await;
    let again = env.agent.delete_session(env.session_id).await;
    assert!(
        matches!(late_draft, Err(SessionError::NotFound)),
        "{late_draft:?}"
    );
    assert!(
        matches!(late_input, Err(AgentError::SessionNotFound)),
        "{late_input:?}"
    );
    assert!(matches!(again, Err(SessionError::NotFound)), "{again:?}");
    let reopened = SessionService::open(env.data_dir()).await?;
    assert!(reopened.list_sessions().is_empty(), "after a restart");
    Ok(())
}

#[tokio::test]
async fn deleting_a_running_session_stops_its_run_and_keeps_its_bound_directory()
-> Result<(), Box<dyn Error>> {
    let requested = Arc::new(Notify::new());
    let env = setup(NeverAnswers(Arc::clone(&requested)), true).await?;
    let bound = env.data_dir().join("project");
    fs::create_dir(&bound)?;
    fs::write(bound.join("kept.txt"), "kept")?;
    let session = env.agent.create_session(Some(&bound)).await?;
    env.agent
        .send_input(SendInputRequest {
            session_id: session.id,
            ..env.request()
        })
        .await?;
    let watch = watch_events(&env.agent, session.id, 0)?;
    requested.notified().await;

    env.agent.delete_session(session.id).await?;

    let _: Vec<_> = watch.collect().await;
    assert_eq!(env.agent.active_message_id(session.id), None, "no run left");
    assert!(!env.sessions.log_path(session.id).exists(), "log");
    assert_eq!(fs::read_to_string(bound.join("kept.txt"))?, "kept");
    Ok(())
}
