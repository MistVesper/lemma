mod failed_turn;

use std::sync::Arc;

use chrono::{DateTime, Utc};
use lemma_core::Adapter;
use lemma_exec::tool::{CancelToken, ExecEnv};
use lemma_store::session::{Message as StoredMessage, SessionService};
use uuid::Uuid;

use crate::agent::context_limit;
use crate::agent::history;
use crate::agent::loop_error::LoopError;
use crate::agent::persist;
use crate::agent::session_event::{SessionEventKind, SessionStatusSnapshot, TurnOutcome};
use crate::agent::session_handle::SessionHandle;
use crate::agent::slot_state::QueuedTurn;
use crate::agent::status_hub::StatusHub;
use crate::agent::stream::{self, StepEnd};
use crate::agent::tool_runtime::ToolRuntime;
use crate::agent::tool_step::ToolsStep;
use crate::agent::turn_closure::TurnClosure;
use crate::failure_log;

#[derive(Debug)]
pub(crate) struct AgentLoop<E, A> {
    pub(super) sessions: SessionService,
    statuses: Arc<StatusHub>,
    pub(super) handle: Arc<SessionHandle<A>>,
    pub(super) tools: ToolRuntime<E>,
    pub(super) session_id: Uuid,
    system_prompt: String,
}

impl<E: ExecEnv, A: Adapter + 'static> AgentLoop<E, A> {
    pub(crate) fn new(
        sessions: SessionService,
        statuses: Arc<StatusHub>,
        handle: Arc<SessionHandle<A>>,
        tools: ToolRuntime<E>,
        session_id: Uuid,
        system_prompt: String,
    ) -> Self {
        Self {
            sessions,
            statuses,
            handle,
            tools,
            session_id,
            system_prompt,
        }
    }

    /// Runs `initial`, whose user message is already appended and announced, then every
    /// queued turn after it.
    pub(crate) async fn run_session(&self, initial: QueuedTurn<A>, cancel: &CancelToken) {
        let mut turn = initial;
        let mut leaf_id = turn.user_message_id;
        loop {
            let started = match self.run_turn(&turn, leaf_id, cancel).await {
                Ok(Some((next_turn, parent_id))) => {
                    turn = next_turn;
                    self.begin_turn(&turn, parent_id).await
                }
                Ok(None) => return,
                Err(err) => Err(err),
            };
            match started {
                Ok(user_id) => leaf_id = user_id,
                Err(err) => return self.fail_turn(&turn, &err).await,
            }
        }
    }

    /// Emits the start of `turn` and its settled user message `user`.
    pub(crate) fn announce_turn(&self, turn: &QueuedTurn<A>, user: Arc<StoredMessage>) {
        let (at, user_id) = (user.created_at, user.id);
        self.handle.slot.emit_at(
            at,
            SessionEventKind::TurnStarted {
                message_id: user_id,
                parent_id: user.parent_id,
                content: turn.content.clone(),
                provider_id: turn.provider_id,
                model: turn.model.clone(),
            },
        );
        self.handle
            .slot
            .emit_at(at, SessionEventKind::MessageSettled { message: user });
        self.publish_status(Some(user_id), None, at);
    }

    async fn run_turn(
        &self,
        turn: &QueuedTurn<A>,
        mut leaf_id: Uuid,
        cancel: &CancelToken,
    ) -> Result<Option<(QueuedTurn<A>, Uuid)>, LoopError> {
        let slot = &self.handle.slot;
        let mut step: u32 = 0;
        loop {
            if cancel.is_cancelled() {
                self.abort_open_turn(turn).await?;
                return Ok(None);
            }
            let entries = {
                let mut state = self.handle.lock_tree().await;
                let loaded = self
                    .handle
                    .ensure_loaded(&mut state, &self.sessions)
                    .await?;
                loaded.tree.context_entries(leaf_id)?
            };
            let messages = history::for_model(
                &entries,
                turn.provider_id,
                &turn.model,
                turn.plan.tool_calling,
                turn.plan.thinking_enabled,
            );
            let req = turn.model_request(
                self.session_id,
                step,
                &self.system_prompt,
                messages,
                self.tools.specs(turn.plan.tool_calling, turn.web_tools()),
            );
            if let Some(failure) = context_limit::over_context(&req, turn.context_window) {
                self.fail_step(turn, failure).await;
                return Ok(None);
            }
            let assistant_id = Uuid::new_v4();
            let assistant_at = Utc::now();
            slot.emit_at(
                assistant_at,
                SessionEventKind::StepStarted {
                    message_id: assistant_id,
                    parent_id: leaf_id,
                    provider_id: turn.provider_id,
                    model: turn.model.clone(),
                },
            );
            let mut outcome = stream::run_stream(
                &turn.adapter,
                req,
                turn.plan.tool_calling,
                &|at, kind| slot.emit_at(at, kind),
                cancel,
            )
            .await;
            let calls_tools = outcome.calls_tools(turn.plan.tool_calling);
            if calls_tools {
                outcome.finish_thinking(Utc::now());
            }
            let assistant_entry = persist::assistant(
                assistant_id,
                self.session_id,
                leaf_id,
                turn.provider_id,
                &turn.model,
                turn.api_format,
                assistant_at,
                &outcome,
            );
            let settled_assistant = self
                .handle
                .append_settled(&self.sessions, assistant_entry)
                .await?;
            slot.emit_at(
                settled_assistant.created_at,
                SessionEventKind::MessageSettled {
                    message: Arc::clone(&settled_assistant),
                },
            );
            leaf_id = assistant_id;

            match outcome.end {
                StepEnd::Completed => {}
                StepEnd::Failed(failure) => {
                    failure_log::log_turn(self.session_id, &failure);
                    self.finish_turn(
                        SessionEventKind::TurnError {
                            failure: failure.clone(),
                        },
                        TurnOutcome::Error { failure },
                        outcome.ended_at,
                    );
                    return Ok(None);
                }
                StepEnd::Aborted => {
                    self.finish_turn(
                        SessionEventKind::TurnAborted,
                        TurnOutcome::Aborted,
                        outcome.ended_at,
                    );
                    return Ok(None);
                }
            }

            if calls_tools {
                match self.run_tools(leaf_id, &outcome.blocks, cancel).await? {
                    ToolsStep::Completed(next_leaf) => {
                        leaf_id = next_leaf;
                        step = step.saturating_add(1);
                        continue;
                    }
                    ToolsStep::Steered { next_leaf, steered } => {
                        return Ok(Some((steered, next_leaf)));
                    }
                }
            }

            let next = slot.finish_step();
            if next.is_none() {
                self.publish_status(None, Some(TurnOutcome::Done), Utc::now());
            }
            return Ok(next.map(|queued| (queued, leaf_id)));
        }
    }

    async fn abort_open_turn(&self, turn: &QueuedTurn<A>) -> Result<(), LoopError> {
        self.handle
            .close_open_turn(
                &self.sessions,
                Some((turn.provider_id, &turn.model, turn.api_format)),
                true,
                &TurnClosure::Aborted,
            )
            .await?;
        self.finish_turn(
            SessionEventKind::TurnAborted,
            TurnOutcome::Aborted,
            Utc::now(),
        );
        Ok(())
    }

    fn finish_turn(&self, terminal: SessionEventKind, outcome: TurnOutcome, at: DateTime<Utc>) {
        self.handle
            .slot
            .finish_with_terminal(terminal, outcome.clone(), at);
        self.publish_status(None, Some(outcome), at);
    }

    async fn begin_turn(&self, turn: &QueuedTurn<A>, parent_id: Uuid) -> Result<Uuid, LoopError> {
        let user_entry = persist::user(
            turn.user_message_id,
            self.session_id,
            Some(parent_id),
            turn.content.clone(),
        );
        let user = self
            .handle
            .append_settled(&self.sessions, user_entry)
            .await?;
        self.announce_turn(turn, user);
        Ok(turn.user_message_id)
    }

    fn publish_status(
        &self,
        active_message_id: Option<Uuid>,
        last_outcome: Option<TurnOutcome>,
        updated_at: DateTime<Utc>,
    ) {
        self.statuses.publish(SessionStatusSnapshot {
            session_id: self.session_id,
            active_message_id,
            last_outcome,
            updated_at,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::{env, fs, io};

    use futures::stream;
    use lemma_core::{
        Adapter, ApiFormat, BoxEventStream, Failure, FailureReason, ModelCapabilities, ModelError,
        ModelRequest, ResolvedTurnPlan, StepParams, StopReason, StreamEvent,
    };
    use lemma_exec::tool::{CancelToken, LocalExecEnv, ToolRegistry};
    use lemma_store::session::{MessageStatus, SessionLogWriter, SessionService};
    use uuid::Uuid;

    use crate::agent::QueueDelivery;
    use crate::agent::branch_target::BranchTarget;
    use crate::agent::open_sessions::OpenSessions;
    use crate::agent::session_event::SessionEventKind;
    use crate::agent::session_handle::SessionHandle;
    use crate::agent::slot_state::QueuedTurn;
    use crate::agent::tool_runtime::ToolRuntime;

    use super::AgentLoop;

    /// Makes the log read-only when asked for a reply, so that the reply cannot be saved.
    #[derive(Debug)]
    struct TextAdapter {
        log_path: PathBuf,
    }

    impl Adapter for TextAdapter {
        async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
            set_read_only(&self.log_path).map_err(|err| {
                ModelError::new(Failure::new(FailureReason::Internal, err.to_string()))
            })?;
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

    fn set_read_only(path: &Path) -> io::Result<()> {
        let mut permissions = fs::metadata(path)?.permissions();
        permissions.set_readonly(true);
        fs::set_permissions(path, permissions)
    }

    #[tokio::test]
    async fn a_log_write_failure_mid_turn_fails_the_turn_and_closes_it()
    -> Result<(), Box<dyn Error>> {
        let dir = env::temp_dir().join(format!("lemma-loop-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        let sessions = SessionService::open(&dir).await?;
        let session = sessions.create(None).await?;
        let log_path = sessions.log_path(session.id);
        let open_sessions: OpenSessions<TextAdapter> = OpenSessions::default();
        let handle = open_sessions.open(session.id);
        let turn = QueuedTurn {
            user_message_id: Uuid::new_v4(),
            content: "hello".to_owned(),
            provider_id: Uuid::new_v4(),
            model: "m".to_owned(),
            delivery: QueueDelivery::FollowUp,
            adapter: TextAdapter {
                log_path: log_path.clone(),
            },
            api_format: ApiFormat::Anthropic,
            context_window: 128_000,
            plan: Box::new(ResolvedTurnPlan {
                tool_calling: false,
                thinking_enabled: false,
                local_web_search: false,
                local_web_fetch: false,
                capabilities: ModelCapabilities::default(),
                step_params: StepParams::default(),
            }),
        };
        let cancel = CancelToken::new();
        {
            let mut state = handle.lock_tree().await;
            handle
                .start_turn(&mut state, &sessions, BranchTarget::ActiveLeaf, &turn)
                .await?;
            handle.slot.start_run(turn.user_message_id, cancel.clone());
        }
        let writable = fs::metadata(&log_path)?.permissions();
        let tools = ToolRuntime::new(
            ToolRegistry::new(),
            LocalExecEnv::open(&dir, cancel.clone()).await?,
        );
        let agent_loop = AgentLoop::new(
            sessions.clone(),
            Arc::clone(&open_sessions.statuses),
            Arc::clone(&handle),
            tools,
            session.id,
            String::new(),
        );

        agent_loop.run_session(turn, &cancel).await;

        let terminal = handle
            .slot
            .state
            .borrow()
            .events
            .last()
            .map(|event| event.kind.clone());
        let Some(SessionEventKind::TurnError { failure }) = &terminal else {
            return Err(format!("the turn fails: {terminal:?}").into());
        };
        assert_eq!(failure.reason, FailureReason::Internal, "{failure:?}");
        assert!(
            failure.detail.starts_with("store error:"),
            "the failure cause is kept: {failure:?}"
        );
        let logged = SessionLogWriter::load(log_path.clone()).await?.0.messages;
        let statuses: Vec<_> = logged.iter().map(|message| message.status).collect();
        assert_eq!(
            statuses,
            [MessageStatus::Done],
            "a read-only log keeps only the user message: {logged:?}"
        );

        fs::set_permissions(&log_path, writable)?;
        let reloaded: SessionHandle<()> = SessionHandle::new(session.id, None);
        let messages = reloaded.list_messages(&sessions).await?.messages;
        let statuses: Vec<_> = messages.iter().map(|message| message.status).collect();
        assert_eq!(
            statuses,
            [MessageStatus::Done, MessageStatus::Error],
            "the failed turn is closed once the log is writable: {messages:?}"
        );
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
