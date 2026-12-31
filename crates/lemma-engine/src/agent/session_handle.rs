mod abort_outcome;
mod deletion;
mod edits;
mod run_control;
mod session_state;
mod settle_error;

use std::sync::Arc;

use chrono::{DateTime, Local, Utc};
use lemma_session::{
    LoadedTree, Message as StoredMessage, SessionEntry, SessionError, SessionLogWriter,
    SessionService,
};
use tokio::sync::{Mutex, watch};
use uuid::Uuid;

use crate::agent::agent_error::AgentError;
use crate::agent::event_buffer::EventBuffer;
use crate::agent::open_sessions::OpenSessions;
use crate::agent::send_input::{InputDelivery, InputDisposition};
use crate::agent::session_event::{SessionEventKind, TurnOutcome};
use crate::agent::session_table::SessionTable;
use crate::agent::transition::{self, Change, RunAfter, UserInput};
use crate::failure_log;

use self::session_state::{LoadedSession, SessionState};

pub(crate) use self::settle_error::SettleError;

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
            state: Mutex::new(SessionState::Unloaded),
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

    pub(crate) async fn wait_idle(&self) {
        let mut events = self.events.subscribe();
        let _ = events
            .wait_for(|_| self.table.active_message_id(self.session_id).is_none())
            .await;
    }

    pub(crate) fn emit(&self, at: DateTime<Utc>, kind: SessionEventKind) {
        self.events.send_modify(|buffer| buffer.push(at, kind));
    }

    /// The session in memory, read from its log when it is not.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] once a deletion has begun, or the error reading the log.
    async fn load<'state>(
        &self,
        state: &'state mut SessionState,
    ) -> Result<&'state mut LoadedSession, SessionError> {
        state.ensure_present()?;
        if matches!(state, SessionState::Unloaded) {
            *state = SessionState::Loaded(self.read_log().await?);
        }
        state.in_memory().ok_or(SessionError::NotFound)
    }

    /// Reads the session from its log, closing a turn an earlier engine left open.
    async fn read_log(&self) -> Result<LoadedSession, SessionError> {
        let path = self.sessions.log_path(self.session_id);
        let (session, messages, log) = SessionLogWriter::load(path).await?;
        let tree = LoadedTree::from_session(session, messages);
        let closing = transition::close_interrupted(&tree, Utc::now(), Uuid::new_v4);
        let run = None;
        let mut session = LoadedSession { tree, log, run };
        self.save_messages(&mut session, &closing).await?;
        self.table.record(session.tree.meta());
        Ok(session)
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

    /// Makes `change`, whose messages are saved, the current state, and publishes its events
    /// and the listed row together, so that a watcher that sees the last event of a run also
    /// sees its outcome.
    fn publish(&self, session: &mut LoadedSession, change: Change) {
        let ended = match change.after {
            RunAfter::Active(run) => {
                session.run = Some(run);
                None
            }
            RunAfter::Ended(ended) => {
                session.run = None;
                Some(ended)
            }
        };
        let active_message_id = session.run.as_ref().map(|run| run.turn.message_id);
        if let Some(TurnOutcome::Error { failure }) = ended.as_ref().map(|run| &run.outcome) {
            failure_log::log_turn(self.session_id, failure);
        }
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
        ApiFormat, ContentBlock, Failure, FailureReason, Message as CoreMessage, ModelCapabilities,
        StopReason, TextContent, TurnParams, WebSearchMode,
    };
    use lemma_session::{BranchTarget, MessageStatus};
    use lemma_workspace::{CancelToken, WorkspaceService};

    use crate::agent::session_event::WatchFrame;
    use crate::agent::session_watch;
    use crate::agent::stream::{StepEnd, StepOutcome};
    use crate::agent::transition::Input;
    use crate::agent::turn::Turn;
    use crate::agent::work::Work;

    use super::abort_outcome::AbortOutcome;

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
            let session = sessions.create(Vec::new(), None).await?;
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
        let frame = watch.next().await;
        assert!(
            matches!(frame, Some(WatchFrame::Events { .. })),
            "{frame:?}"
        );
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

    #[tokio::test]
    async fn an_abort_names_whether_a_run_was_active() -> Result<(), Box<dyn Error>> {
        let session = StoredSession::new().await?;
        assert_eq!(session.handle.abort().await, AbortOutcome::NoActiveRun);
        session.send(Uuid::new_v4()).await?;
        assert_eq!(session.handle.abort().await, AbortOutcome::Applied);
        assert_eq!(session.handle.abort().await, AbortOutcome::Applied);

        session.handle.settle(answered()).await?;

        assert_eq!(session.handle.abort().await, AbortOutcome::NoActiveRun);
        Ok(())
    }

    #[tokio::test]
    async fn a_report_without_an_active_run_is_refused_and_changes_nothing()
    -> Result<(), Box<dyn Error>> {
        let session = StoredSession::new().await?;
        let unloaded = session.handle.settle(answered()).await;
        session.send(Uuid::new_v4()).await?;
        session.handle.settle(answered()).await?;

        let idle = session.handle.settle(answered()).await;
        session
            .handle
            .fail(Failure::new(FailureReason::Internal, String::new()))
            .await;

        assert!(
            matches!(unloaded, Err(SettleError::NoActiveRun)),
            "{unloaded:?}"
        );
        assert!(matches!(idle, Err(SettleError::NoActiveRun)), "{idle:?}");
        let messages = session.handle.read().await?.0.messages;
        assert_eq!(messages.len(), 2, "{messages:?}");
        Ok(())
    }

    #[tokio::test]
    async fn a_session_being_deleted_answers_only_the_reports_of_its_run()
    -> Result<(), Box<dyn Error>> {
        let session = StoredSession::new().await?;
        session.send(Uuid::new_v4()).await?;
        let workspaces = WorkspaceService::open(&session.dir).await?;
        let handle = &session.handle;
        let mut deletion = Box::pin(handle.delete(&session.open_sessions, &workspaces));
        assert!(
            futures::poll!(&mut deletion).is_pending(),
            "the run is active"
        );

        let read = handle.read().await.map(|_| ());
        let renamed = handle.rename("late").await.map(|_| ());
        let drafted = handle.set_draft("late").await;
        for refused in [read, renamed, drafted] {
            assert!(
                matches!(refused, Err(SessionError::NotFound)),
                "{refused:?}"
            );
        }
        let work = handle.settle(Input::Stopped).await?;
        assert!(work.is_none(), "{work:?}");
        let ended = handle.table.find(handle.session_id);
        let ended = ended.and_then(|row| row.last_run).map(|run| run.outcome);
        assert_eq!(ended, Some(TurnOutcome::Aborted));

        deletion.await?;

        assert!(!handle.sessions.log_path(handle.session_id).exists());
        let read = handle.read().await;
        assert!(matches!(read, Err(SessionError::NotFound)), "{read:?}");
        Ok(())
    }

    #[tokio::test]
    async fn a_run_that_cannot_save_its_end_does_not_block_the_deletion()
    -> Result<(), Box<dyn Error>> {
        let session = StoredSession::new().await?;
        session.send(Uuid::new_v4()).await?;
        let workspaces = WorkspaceService::open(&session.dir).await?;
        let handle = &session.handle;
        let mut deletion = Box::pin(handle.delete(&session.open_sessions, &workspaces));
        assert!(
            futures::poll!(&mut deletion).is_pending(),
            "the run is active"
        );

        session.set_read_only(true)?;
        handle
            .fail(Failure::new(FailureReason::Internal, String::new()))
            .await;
        session.set_read_only(false)?;

        deletion.await?;
        assert!(!handle.sessions.log_path(handle.session_id).exists());
        Ok(())
    }
}
