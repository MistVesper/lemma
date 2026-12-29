mod edits;

use std::sync::Arc;

use chrono::{DateTime, Local, Utc};
use lemma_core::Failure;
use lemma_session::{
    LoadedTree, Message as StoredMessage, SessionEntry, SessionError, SessionLogWriter,
    SessionService,
};
use lemma_workspace::WorkspaceService;
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

use crate::agent::agent_error::AgentError;
use crate::agent::event_buffer::EventBuffer;
use crate::agent::open_sessions::OpenSessions;
use crate::agent::run::Run;
use crate::agent::send_input::{InputDelivery, InputDisposition};
use crate::agent::session_event::{EndedRun, SessionEventKind, TurnOutcome};
use crate::agent::session_table::SessionTable;
use crate::agent::transition::{self, Change, Input, UserInput};
use crate::agent::work::{self, Work};
use crate::failure_log;

/// Single writer of one session.
///
/// Every change holds the session lock and follows one order: append to the log, update the
/// tree and the stored session list, publish events and the listed row, derive the next work.
/// A failed append stops it before any of the later steps.
#[derive(Debug)]
pub(crate) struct SessionHandle {
    pub(crate) session_id: Uuid,
    pub(crate) events: watch::Sender<EventBuffer>,
    pub(crate) table: Arc<SessionTable>,
    sessions: SessionService,
    state: Mutex<SessionState>,
}

#[derive(Debug)]
struct SessionState {
    deleting: bool,
    loaded: Option<LoadedSession>,
}

#[derive(Debug)]
struct LoadedSession {
    tree: LoadedTree,
    log: SessionLogWriter,
    run: Option<Run>,
}

impl SessionState {
    fn next_work(&self) -> Result<Option<Work>, SessionError> {
        let session = self.loaded.as_ref();
        session.map_or(Ok(None), |session| {
            work::next_work(&session.tree, session.run.as_ref())
        })
    }
}

impl SessionHandle {
    pub(crate) fn new(
        session_id: Uuid,
        sessions: SessionService,
        table: Arc<SessionTable>,
    ) -> Self {
        Self {
            session_id,
            events: watch::Sender::new(EventBuffer::new()),
            table,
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
        input: UserInput,
        open_sessions: &OpenSessions,
    ) -> Result<InputDisposition, AgentError> {
        let mut state = self.state.lock().await;
        let session = self.load(&mut state).await?;
        let disposition = match input.delivery {
            _ if session.run.is_none() => InputDisposition::Started,
            InputDelivery::Steer => InputDisposition::QueuedSteer,
            InputDelivery::Start | InputDelivery::FollowUp => InputDisposition::QueuedFollowUp,
        };
        let (run, now) = (session.run.as_ref(), Local::now().fixed_offset());
        let change = transition::accept(&session.tree, run, input, now, Uuid::new_v4)?;
        self.save_messages(session, &change.messages).await?;
        if disposition == InputDisposition::Started {
            self.events.send_modify(|buffer| {
                buffer.clear();
                open_sessions.hold_unwatched_run(self);
            });
        }
        self.publish(session, change);
        Ok(disposition)
    }

    /// The first work of the run that has just started.
    pub(crate) async fn first_work(&self) -> Result<Option<Work>, SessionError> {
        self.state.lock().await.next_work()
    }

    /// Applies what the active run reports and returns its next work, or `None` once it has
    /// ended. Both happen under one lock, so that a run started right after belongs to its own
    /// task alone.
    pub(crate) async fn settle(&self, input: Input) -> Result<Option<Work>, SessionError> {
        let mut state = self.state.lock().await;
        self.apply(&mut state, input).await?;
        state.next_work()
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

    /// Cancels the work in flight of the active run and empties its queue.
    pub(crate) async fn abort(&self) -> Result<(), SessionError> {
        let mut state = self.state.lock().await;
        self.apply(&mut state, Input::Abort).await
    }

    /// Aborts the active run, waits for it to end, then deletes the session's files.
    /// Unless that fails, the session answers as deleted from the start; it stays listed until
    /// its files are gone.
    pub(crate) async fn delete(
        &self,
        open_sessions: &OpenSessions,
        workspaces: &WorkspaceService,
    ) -> Result<(), SessionError> {
        {
            let mut state = self.state.lock().await;
            if state.deleting {
                return Err(SessionError::NotFound);
            }
            self.apply(&mut state, Input::Abort).await?;
            state.deleting = true;
        }
        self.wait_idle().await;
        let mut state = self.state.lock().await;
        state.loaded = None;
        let deleted = self.delete_files(workspaces).await;
        state.deleting = deleted.is_ok();
        if deleted.is_ok() {
            open_sessions.release_run(self.session_id);
            self.table.remove(self.session_id);
        } else {
            let draft = self.sessions.draft(Some(self.session_id)).await;
            self.table.set_draft(self.session_id, &draft);
        }
        deleted
    }

    /// Deletes the draft, then the scratch directory, then the log, which keeps the session
    /// listed until the end.
    async fn delete_files(&self, workspaces: &WorkspaceService) -> Result<(), SessionError> {
        let id = self.session_id;
        self.sessions.set_draft(Some(id), "").await?;
        workspaces.delete_scratch(id).await?;
        self.sessions.delete(id).await
    }

    pub(crate) async fn wait_idle(&self) {
        let mut events = self.events.subscribe();
        let _ = events
            .wait_for(|_| self.table.active_message_id(self.session_id).is_none())
            .await;
    }

    pub(crate) fn emit(&self, at: DateTime<Utc>, kind: SessionEventKind) {
        self.events.send_modify(|buffer| buffer.push(at, kind));
    }

    /// The session in memory, read from its log when it is not, closing a turn an earlier
    /// engine left open.
    async fn load<'state>(
        &self,
        state: &'state mut SessionState,
    ) -> Result<&'state mut LoadedSession, SessionError> {
        if state.deleting {
            return Err(SessionError::NotFound);
        }
        let session = match state.loaded.take() {
            Some(session) => session,
            None => {
                let path = self.sessions.log_path(self.session_id);
                let (session, messages, log) = SessionLogWriter::load(path).await?;
                let tree = LoadedTree::from_session(session, messages);
                let closing = transition::close_interrupted(&tree, Utc::now(), Uuid::new_v4);
                let run = None;
                let mut session = LoadedSession { tree, log, run };
                self.save_messages(&mut session, &closing).await?;
                self.table.record(session.tree.meta());
                session
            }
        };
        Ok(state.loaded.insert(session))
    }

    async fn save_messages(
        &self,
        session: &mut LoadedSession,
        messages: &[Arc<StoredMessage>],
    ) -> Result<(), SessionError> {
        if messages.is_empty() {
            return Ok(());
        }
        let title = lemma_session::initial_title(session.tree.meta(), messages);
        let mut records: Vec<_> = messages
            .iter()
            .map(|message| SessionEntry::from(message.as_ref()))
            .collect();
        if let Some((title, updated_at)) = title.clone() {
            records.push(SessionEntry::SessionInfo { title, updated_at });
        }
        self.save(session, &records, |tree| {
            for message in messages {
                tree.push(Arc::clone(message));
            }
            if let Some((title, _)) = title {
                tree.apply_rename(title);
            }
        })
        .await
    }

    /// Saves `record`, then applies it to the tree and the listed row.
    async fn edit<R>(
        &self,
        session: &mut LoadedSession,
        record: SessionEntry,
        apply: impl FnOnce(&mut LoadedTree) -> R,
    ) -> Result<R, SessionError> {
        let applied = self.save(session, &[record], apply).await?;
        self.table.record(session.tree.meta());
        Ok(applied)
    }

    /// Appends `records` as one batch, then applies them to the tree and the stored session
    /// list.
    async fn save<R>(
        &self,
        session: &mut LoadedSession,
        records: &[SessionEntry],
        apply: impl FnOnce(&mut LoadedTree) -> R,
    ) -> Result<R, SessionError> {
        session.log.append(records).await?;
        let applied = apply(&mut session.tree);
        self.sessions.record_append(session.tree.meta());
        Ok(applied)
    }

    /// Applies `input` to the active run, if any. A failed run ends even when its closing
    /// records cannot be saved.
    async fn apply(&self, state: &mut SessionState, input: Input) -> Result<(), SessionError> {
        if let Some(session) = &mut state.loaded
            && let Some(run) = &session.run
        {
            if matches!(input, Input::Abort) {
                run.cancel.cancel();
            }
            let failed = matches!(input, Input::Failed(_));
            let now = Local::now().fixed_offset();
            let mut change = transition::settle(&session.tree, run, input, now, Uuid::new_v4);
            let saved = self.save_messages(session, &change.messages).await;
            if saved.is_err() {
                let settled = |kind: &_| matches!(kind, SessionEventKind::MessageSettled { .. });
                change.events.retain(|(_, kind)| !settled(kind));
            }
            if saved.is_ok() || failed {
                self.publish(session, change);
            }
            return saved;
        }
        Ok(())
    }

    /// Makes `change`, whose messages are saved, the current state, and publishes its events
    /// and the listed row together, so that a watcher that sees the last event of a run also
    /// sees its outcome.
    fn publish(&self, session: &mut LoadedSession, change: Change) {
        session.run = change.run;
        let active_message_id = session.run.as_ref().map(|run| run.turn.message_id);
        if let Some(TurnOutcome::Error { failure }) = &change.outcome {
            failure_log::log_turn(self.session_id, failure);
        }
        let ended = change.outcome.map(|outcome| EndedRun {
            outcome,
            ended_at: change.at,
        });
        self.events.send_modify(|buffer| {
            for (at, kind) in change.events {
                buffer.push(at, kind);
            }
            self.table
                .record_run(session.tree.meta(), active_message_id, ended);
        });
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::path::PathBuf;
    use std::{env, fs, io};

    use futures::{StreamExt, future};
    use lemma_ai::{ModelAdapter, resolve_turn_params};
    use lemma_core::{
        ApiFormat, ContentBlock, FailureReason, Message as CoreMessage, ModelCapabilities,
        StopReason, TextContent, TurnParams, WebSearchMode,
    };
    use lemma_session::{BranchTarget, MessageStatus};
    use lemma_workspace::CancelToken;

    use crate::agent::session_watch;
    use crate::agent::stream::{StepEnd, StepOutcome};
    use crate::agent::turn::Turn;

    use super::*;

    struct StoredSession {
        dir: PathBuf,
        open_sessions: Arc<OpenSessions>,
        handle: Arc<SessionHandle>,
    }

    impl StoredSession {
        async fn new() -> Result<Self, SessionError> {
            let dir = env::temp_dir().join(format!("lemma-handle-{}", Uuid::new_v4()));
            fs::create_dir_all(&dir)?;
            let sessions = SessionService::open(&dir).await?;
            let session = sessions.create(Vec::new()).await?;
            let open_sessions = Arc::new(OpenSessions::new(sessions));
            let handle = open_sessions.open(session.id)?;
            Ok(Self {
                dir,
                open_sessions,
                handle,
            })
        }

        async fn send(&self, message_id: Uuid) -> Result<InputDisposition, AgentError> {
            let plan = resolve_turn_params(
                ApiFormat::AnthropicMessages,
                ModelCapabilities::default(),
                &[],
                &TurnParams::ModelDefaults,
                WebSearchMode::Tool,
            );
            let turn = Arc::new(Turn {
                message_id,
                content: "hello".to_owned(),
                endpoint_id: "vendor:anthropic-messages".to_owned(),
                model: "m".to_owned(),
                adapter: ModelAdapter::scripted(|_| future::pending()),
                api_format: ApiFormat::AnthropicMessages,
                context_window: Some(1000),
                plan,
            });
            let input = UserInput {
                turn,
                delivery: InputDelivery::FollowUp,
                branch: BranchTarget::ActiveLeaf,
                directories: Arc::default(),
                shell: "sh",
                cancel: CancelToken::new(),
            };
            self.handle.send(input, &self.open_sessions).await
        }

        fn set_read_only(&self, read_only: bool) -> io::Result<()> {
            let log = self.handle.sessions.log_path(self.handle.session_id);
            let mut permissions = fs::metadata(&log)?.permissions();
            permissions.set_readonly(read_only);
            fs::set_permissions(log, permissions)
        }
    }

    impl Drop for StoredSession {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn answered() -> Input {
        let ended_at = Utc::now();
        Input::StepFinished {
            message_id: Uuid::new_v4(),
            started_at: ended_at,
            outcome: StepOutcome {
                blocks: vec![ContentBlock::Text(TextContent {
                    text: "done".to_owned(),
                })],
                stop_reason: StopReason::Stop,
                usage: None,
                end: StepEnd::Completed,
                ended_at,
            },
        }
    }

    #[tokio::test]
    async fn a_run_started_right_after_the_last_save_gives_no_work_to_the_run_before()
    -> Result<(), Box<dyn Error>> {
        let session = StoredSession::new().await?;
        session.send(Uuid::new_v4()).await?;
        let second = Uuid::new_v4();
        let held = session.handle.state.lock().await;
        let mut last_save = Box::pin(session.handle.settle(answered()));
        let mut next_input = Box::pin(session.send(second));
        assert!(futures::poll!(&mut last_save).is_pending());
        assert!(futures::poll!(&mut next_input).is_pending());
        drop(held);

        let (work, disposition) = future::join(last_save, next_input).await;

        let work = work?;
        assert!(work.is_none(), "the first run has ended: {work:?}");
        assert_eq!(disposition?, InputDisposition::Started);
        let first = session.handle.first_work().await?;
        assert!(
            matches!(&first, Some(Work::Model { parent_id, .. }) if *parent_id == second),
            "{first:?}"
        );
        Ok(())
    }

    #[tokio::test]
    async fn an_input_that_cannot_be_saved_leaves_the_session_in_memory_unchanged()
    -> Result<(), Box<dyn Error>> {
        let session = StoredSession::new().await?;
        session.set_read_only(true)?;

        let sent = session.send(Uuid::new_v4()).await;
        session.set_read_only(false)?;

        assert!(matches!(sent, Err(AgentError::Store(_))), "{sent:?}");
        let (tree, row) = session.handle.read().await?;
        assert!(tree.messages.is_empty(), "{tree:?}");
        assert_eq!(row.session.title, "", "no title without its message");
        let work = session.handle.first_work().await?;
        assert!(work.is_none(), "no run starts: {work:?}");
        session.send(Uuid::new_v4()).await?;
        let (tree, row) = session.handle.read().await?;
        assert_eq!(row.session.title, "hello");
        assert_eq!(row.session.updated_at, tree.messages[0].created_at);
        Ok(())
    }

    #[tokio::test]
    async fn a_failed_turn_that_stays_open_is_closed_before_the_next_input()
    -> Result<(), Box<dyn Error>> {
        let session = StoredSession::new().await?;
        session.send(Uuid::new_v4()).await?;
        session.set_read_only(true)?;
        let failure = Failure::new(FailureReason::Internal, "store error".to_owned());
        session.handle.fail(failure).await;
        session.set_read_only(false)?;

        let disposition = session.send(Uuid::new_v4()).await?;

        assert_eq!(disposition, InputDisposition::Started);
        let messages = session.handle.read().await?.0.messages;
        let settled: Vec<_> = messages.iter().map(|m| (&m.body, m.status)).collect();
        assert!(
            matches!(
                settled[..],
                [
                    (CoreMessage::User { .. }, MessageStatus::Done),
                    (CoreMessage::Assistant { .. }, MessageStatus::Error),
                    (CoreMessage::User { .. }, MessageStatus::Done)
                ]
            ),
            "{settled:?}"
        );
        Ok(())
    }

    #[tokio::test]
    async fn a_watcher_of_the_run_before_does_not_free_an_unwatched_run()
    -> Result<(), Box<dyn Error>> {
        let session = StoredSession::new().await?;
        session.send(Uuid::new_v4()).await?;
        let (sessions, handle) = (&session.open_sessions, &session.handle);
        let watch = session_watch::watch_frames(Arc::clone(sessions), Arc::clone(handle), 0, 0);
        let mut watch = Box::pin(watch);
        assert!(watch.next().await.is_some_and(|frame| !frame.reset));
        session.handle.settle(answered()).await?;
        session.send(Uuid::new_v4()).await?;

        let holders = Arc::strong_count(&session.handle);
        drop(watch);

        assert_eq!(
            Arc::strong_count(&session.handle),
            holders - 1,
            "only the watcher itself lets go"
        );
        Ok(())
    }
}
