//! Session deletion through the agent: a run is stopped first, a failed step can be
//! retried, and the directory the session worked in is kept.

mod common;

use std::error::Error;
use std::fs;
use std::sync::Arc;

use futures::{FutureExt, StreamExt, stream};
use lemma_ai::{BoxEventStream, ModelError, ModelRequest, StreamEvent};
use lemma_core::StopReason;
use lemma_engine::agent::{
    AgentError, ConnectionId, InputDelivery, InputDisposition, SendInputRequest, SessionEventKind,
};
use lemma_session::{MessageStatus, SessionError, SessionService};
use tokio::sync::Notify;

use crate::common::{DataDir, Script, setup, watch_events};

#[derive(Debug)]
struct Answers;

impl Script for Answers {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Ok(Box::pin(stream::iter([Ok(StreamEvent::Done {
            stop_reason: StopReason::Stop,
            usage: None,
        })])))
    }
}

#[derive(Debug)]
struct NeverAnswers(Arc<Notify>);

impl Script for NeverAnswers {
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
    let scratch = env.workspaces.scratch_path(env.session_id);
    assert!(scratch.is_dir(), "the turn generated the scratch directory");
    env.agent.set_draft(Some(env.session_id), "unsent").await?;
    let obstacle = env.data_dir().join("drafts.json.tmp");
    fs::create_dir(&obstacle)?;
    let mut changes = Box::pin(env.agent.watch_sessions());
    changes.next().await;

    let failed = env.agent.delete_session(env.session_id).await;

    assert!(matches!(failed, Err(SessionError::Store(_))), "{failed:?}");
    let stored: Vec<_> = env.sessions.list_sessions().iter().map(|s| s.id).collect();
    assert_eq!(stored, [env.session_id], "the session stays listed");
    assert_eq!(changes.next().now_or_never(), None, "and so it does here");
    assert!(scratch.is_dir(), "scratch outlives the draft");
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
    let unlisted = changes.next().await.map(|change| change.deleted);
    assert_eq!(unlisted, Some(vec![env.session_id]));

    assert!(!scratch.exists(), "scratch directory");
    assert!(!env.session_log().exists(), "log");
    assert_eq!(env.agent.draft(Some(env.session_id)).await, "", "draft");
    assert!(env.sessions.list_sessions().is_empty(), "session list");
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
    let bound = DataDir::new();
    fs::create_dir(&bound.0)?;
    fs::write(bound.0.join("kept.txt"), "kept")?;
    let directories = [bound.0.display().to_string()];
    let creator = ConnectionId::ENGINE;
    let directories = env.agent.normalize_directories(&directories).await?;
    let session = env.agent.create_session(directories, None, creator).await?;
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
    assert_eq!(fs::read_to_string(bound.0.join("kept.txt"))?, "kept");
    Ok(())
}

#[tokio::test]
async fn once_a_deletion_begins_no_input_queues_and_the_session_is_unlisted_at_its_end()
-> Result<(), Box<dyn Error>> {
    let requested = Arc::new(Notify::new());
    let env = setup(NeverAnswers(Arc::clone(&requested)), false).await?;
    env.agent.send_input(env.request()).await?;
    requested.notified().await;
    let mut changes = Box::pin(env.agent.watch_sessions());
    changes.next().await;

    let mut deletion = Box::pin(env.agent.delete_session(env.session_id));
    assert!(
        futures::poll!(&mut deletion).is_pending(),
        "the run is active"
    );
    let queued = env
        .agent
        .send_input(SendInputRequest {
            delivery: InputDelivery::FollowUp,
            ..env.request()
        })
        .await;
    let repeated = env.agent.delete_session(env.session_id).await;
    deletion.await?;

    assert!(
        matches!(repeated, Err(SessionError::NotFound)),
        "{repeated:?}"
    );
    assert!(
        matches!(queued, Err(AgentError::SessionNotFound)),
        "{queued:?}"
    );
    let change = changes.next().now_or_never().flatten();
    assert_eq!(
        change.map(|change| (change.rows, change.deleted)),
        Some((Vec::new(), vec![env.session_id]))
    );
    Ok(())
}

#[tokio::test]
async fn a_running_session_whose_deletion_fails_is_idle_and_takes_the_next_input()
-> Result<(), Box<dyn Error>> {
    let requested = Arc::new(Notify::new());
    let env = setup(NeverAnswers(Arc::clone(&requested)), false).await?;
    env.agent.set_draft(Some(env.session_id), "unsent").await?;
    fs::create_dir(env.data_dir().join("drafts.json.tmp"))?;
    env.agent.send_input(env.request()).await?;
    requested.notified().await;

    let failed = env.agent.delete_session(env.session_id).await;

    assert!(matches!(failed, Err(SessionError::Store(_))), "{failed:?}");
    assert_eq!(env.agent.active_message_id(env.session_id), None);
    let messages = env.agent.list_messages(env.session_id).await?.messages;
    assert!(
        matches!(messages.as_slice(), [_, reply] if reply.status == MessageStatus::Aborted),
        "the aborted reply is saved: {messages:?}"
    );
    let next = env.agent.send_input(env.request()).await?;
    assert_eq!(next.disposition, InputDisposition::Started);
    assert_eq!(
        env.agent.active_message_id(env.session_id),
        Some(next.message_id)
    );
    Ok(())
}

#[tokio::test]
async fn a_scratch_directory_that_cannot_be_deleted_keeps_the_log() -> Result<(), Box<dyn Error>> {
    let env = setup(Answers, true).await?;
    env.agent.set_draft(Some(env.session_id), "unsent").await?;
    let scratch = env.workspaces.scratch_path(env.session_id);
    fs::create_dir_all(scratch.parent().ok_or("no parent")?)?;
    fs::write(&scratch, "not a directory")?;

    let failed = env.agent.delete_session(env.session_id).await;

    assert!(matches!(failed, Err(SessionError::Store(_))), "{failed:?}");
    assert!(env.session_log().exists(), "the log outlives it");
    assert_eq!(env.agent.draft(Some(env.session_id)).await, "", "draft");

    fs::remove_file(&scratch)?;
    env.agent.delete_session(env.session_id).await?;
    assert!(!env.session_log().exists(), "log");
    Ok(())
}
