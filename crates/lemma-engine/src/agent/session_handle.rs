mod edits;

use std::sync::Arc;

use chrono::{DateTime, Utc};
use lemma_core::Failure;
use lemma_store::session::{
    Message as StoredMessage, SessionEntry, SessionError, SessionLogWriter, SessionService,
};
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

use crate::agent::agent_error::AgentError;
use crate::agent::event_buffer::EventBuffer;
use crate::agent::loaded_tree::LoadedTree;
use crate::agent::open_sessions::OpenSessions;
use crate::agent::run::Run;
use crate::agent::send_input::{InputDelivery, InputDisposition};
use crate::agent::session_event::{SessionEventKind, SessionStatusSnapshot, TurnOutcome};
use crate::agent::status_hub::StatusHub;
use crate::agent::transition::{self, Change, Input, UserInput};
use crate::agent::work::{self, Work};
use crate::failure_log;

/// Single writer of one session.
///
/// Every change holds the session lock and follows one order: append to the log, update the
/// tree and the session list, publish events and status, derive the next work. A failed
/// append stops it before any of the later steps.
#[derive(Debug)]
pub(crate) struct SessionHandle<A> {
    pub(crate) session_id: Uuid,
    pub(crate) events: watch::Sender<EventBuffer>,
    pub(crate) statuses: Arc<StatusHub>,
    sessions: SessionService,
    state: Mutex<SessionState<A>>,
}

#[derive(Debug)]
struct SessionState<A> {
    deleting: bool,
    loaded: Option<LoadedSession<A>>,
}

#[derive(Debug)]
struct LoadedSession<A> {
    tree: LoadedTree,
    log: SessionLogWriter,
    run: Option<Run<A>>,
}

impl<A> SessionHandle<A> {
    pub(crate) fn new(
        session_id: Uuid,
        sessions: SessionService,
        statuses: Arc<StatusHub>,
    ) -> Self {
        Self {
            session_id,
            events: watch::Sender::new(EventBuffer::new()),
            statuses,
            sessions,
            state: Mutex::new(SessionState {
                deleting: false,
                loaded: None,
            }),
        }
    }

    /// Starts a run with `input`, held in `open_sessions` until it is watched, or queues it on
    /// the active run.
    pub(crate) async fn send(
        self: &Arc<Self>,
        input: UserInput<A>,
        open_sessions: &OpenSessions<A>,
    ) -> Result<InputDisposition, AgentError> {
        let mut state = self.state.lock().await;
        let session = self.load(&mut state).await?;
        let disposition = match input.delivery {
            _ if session.run.is_none() => InputDisposition::Started,
            InputDelivery::Steer => InputDisposition::QueuedSteer,
            InputDelivery::Start | InputDelivery::FollowUp => InputDisposition::QueuedFollowUp,
        };
        let run = session.run.as_ref();
        let change = transition::accept(&session.tree, run, input, Utc::now(), Uuid::new_v4)?;
        self.save_messages(session, &change.messages).await?;
        if disposition == InputDisposition::Started {
            open_sessions.hold_unwatched_run(self);
        }
        self.publish(session, change, false);
        Ok(disposition)
    }

    /// The next work of the active run, or `None` once it has ended.
    pub(crate) async fn next_work(&self) -> Result<Option<Work<A>>, SessionError> {
        let state = self.state.lock().await;
        let session = state.loaded.as_ref();
        session.map_or(Ok(None), |session| {
            work::next_work(&session.tree, session.run.as_ref())
        })
    }

    /// Applies what the active run reports.
    pub(crate) async fn settle(&self, input: Input) -> Result<(), SessionError> {
        let mut state = self.state.lock().await;
        self.apply(&mut state, input).await.map(drop)
    }

    /// Ends the active run with `failure`. When the closing records cannot be saved either,
    /// the session leaves memory, so that its next load closes the turn.
    pub(crate) async fn fail(&self, failure: Failure) {
        let mut state = self.state.lock().await;
        if let Err(err) = self.apply(&mut state, Input::Failed(failure)).await {
            tracing::warn!(session_id = %self.session_id, error = %err, "failed turn left open");
            state.loaded = None;
        }
    }

    /// Cancels the work in flight of the active run and empties its queue, which saves nothing
    /// and so cannot fail.
    pub(crate) async fn abort(&self) {
        let _ = self.settle(Input::Abort).await;
    }

    /// Aborts the active run, waits for it to end, then deletes the session's draft and log.
    /// Unless that fails, the session answers as deleted from the start. Its status is cleared
    /// once: when the run ends, or with the files when none was active.
    pub(crate) async fn delete(&self, open_sessions: &OpenSessions<A>) -> Result<(), SessionError> {
        let was_running = {
            let mut state = self.state.lock().await;
            if state.deleting {
                return Err(SessionError::NotFound);
            }
            let was_running = self.apply(&mut state, Input::Abort).await?;
            state.deleting = true;
            was_running
        };
        self.wait_idle().await;
        let mut state = self.state.lock().await;
        state.loaded = None;
        let deleted = self.sessions.delete(self.session_id).await;
        state.deleting = deleted.is_ok();
        if deleted.is_ok() {
            open_sessions.release_run(self.session_id);
        }
        if deleted.is_ok() && !was_running {
            self.statuses.clear(self.session_id);
        }
        deleted
    }

    pub(crate) async fn wait_idle(&self) {
        let mut events = self.events.subscribe();
        let _ = events
            .wait_for(|_| self.statuses.active_message_id(self.session_id).is_none())
            .await;
    }

    pub(crate) fn emit(&self, at: DateTime<Utc>, kind: SessionEventKind) {
        self.events.send_modify(|buffer| buffer.push(at, kind));
    }

    /// The session in memory, read from its log when it is not, closing a turn an earlier
    /// engine left open.
    async fn load<'state>(
        &self,
        state: &'state mut SessionState<A>,
    ) -> Result<&'state mut LoadedSession<A>, SessionError> {
        if state.deleting {
            return Err(SessionError::NotFound);
        }
        let session = match state.loaded.take() {
            Some(session) => session,
            None => {
                let path = self.sessions.log_path(self.session_id);
                let (parsed, log) = SessionLogWriter::load(path).await?;
                let tree = LoadedTree::from_session(parsed.session(), parsed.messages);
                let closing = transition::close_interrupted(&tree, Utc::now(), Uuid::new_v4);
                let run = None;
                let mut session = LoadedSession { tree, log, run };
                self.save_messages(&mut session, &closing).await?;
                session
            }
        };
        Ok(state.loaded.insert(session))
    }

    async fn save_messages(
        &self,
        session: &mut LoadedSession<A>,
        messages: &[Arc<StoredMessage>],
    ) -> Result<(), SessionError> {
        if messages.is_empty() {
            return Ok(());
        }
        let records: Vec<_> = messages
            .iter()
            .map(|message| SessionEntry::from(message.as_ref()))
            .collect();
        self.save(session, &records, |tree| {
            for message in messages {
                tree.push(Arc::clone(message));
            }
        })
        .await
    }

    /// Appends `records` as one batch, then applies them to the tree and the session list.
    async fn save<R>(
        &self,
        session: &mut LoadedSession<A>,
        records: &[SessionEntry],
        apply: impl FnOnce(&mut LoadedTree) -> R,
    ) -> Result<R, SessionError> {
        session.log.append(records).await?;
        let applied = apply(&mut session.tree);
        self.sessions.record_append(&session.tree.meta);
        Ok(applied)
    }

    /// Applies `input` to the active run; `false` when no run is active. A failed run ends
    /// even when its closing records cannot be saved.
    async fn apply(&self, state: &mut SessionState<A>, input: Input) -> Result<bool, SessionError> {
        if let Some(session) = &mut state.loaded
            && let Some(run) = &session.run
        {
            if matches!(input, Input::Abort) {
                run.cancel.cancel();
            }
            let failed = matches!(input, Input::Failed(_));
            let mut change =
                transition::settle(&session.tree, run, input, Utc::now(), Uuid::new_v4);
            let saved = self.save_messages(session, &change.messages).await;
            if saved.is_err() {
                let settled = |kind: &_| matches!(kind, SessionEventKind::MessageSettled { .. });
                change.events.retain(|(_, kind)| !settled(kind));
            }
            if saved.is_ok() || failed {
                self.publish(session, change, state.deleting);
            }
            return saved.map(|()| true);
        }
        Ok(false)
    }

    /// Makes `change`, whose messages are saved, the current state, and publishes its events
    /// and status together, so that a watcher that sees the last event of a run also sees its
    /// outcome. The end of a run while `deleting` clears the status instead.
    fn publish(&self, session: &mut LoadedSession<A>, change: Change<A>, deleting: bool) {
        let active = |run: &Option<Run<A>>| run.as_ref().map(|run| run.turn.message_id);
        let previous = active(&session.run);
        session.run = change.run;
        let active_message_id = active(&session.run);
        if let Some(TurnOutcome::Error { failure }) = &change.outcome {
            failure_log::log_turn(self.session_id, failure);
        }
        self.events.send_modify(|buffer| {
            if previous.is_none() {
                buffer.clear();
            }
            for (at, kind) in change.events {
                buffer.push(at, kind);
            }
            if deleting && active_message_id.is_none() {
                self.statuses.clear(self.session_id);
            } else if active_message_id != previous {
                self.statuses.publish(SessionStatusSnapshot {
                    session_id: self.session_id,
                    active_message_id,
                    last_outcome: change.outcome,
                    updated_at: change.at,
                });
            }
        });
    }
}
