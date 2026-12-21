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
use crate::agent::session_runs::SessionRuns;
use crate::agent::slot_state::{NextTurn, QueuedTurn};
use crate::agent::stream::{self, StepEnd};
use crate::agent::tool_runtime::ToolRuntime;
use crate::agent::tool_step::ToolsStep;
use crate::agent::turn_closure::TurnClosure;
use crate::failure_log;

#[derive(Debug)]
pub(crate) struct AgentLoop<E, A> {
    pub(super) sessions: SessionService,
    runs: Arc<SessionRuns<A>>,
    pub(super) handle: Arc<SessionHandle<A>>,
    pub(super) tools: ToolRuntime<E>,
    pub(super) session_id: Uuid,
    system_prompt: String,
}

impl<E: ExecEnv, A: Adapter + 'static> AgentLoop<E, A> {
    pub(crate) fn new(
        sessions: SessionService,
        runs: Arc<SessionRuns<A>>,
        handle: Arc<SessionHandle<A>>,
        tools: ToolRuntime<E>,
        session_id: Uuid,
        system_prompt: String,
    ) -> Self {
        Self {
            sessions,
            runs,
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
                let (tree, _) = self
                    .handle
                    .ensure_loaded(&mut state, &self.sessions)
                    .await?;
                tree.context_entries(leaf_id)?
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

            match slot.finish_step() {
                NextTurn::Continue(queued) => return Ok(Some((queued, leaf_id))),
                NextTurn::Finished { retention_gen } => {
                    self.publish_status(None, Some(TurnOutcome::Done), Utc::now());
                    self.runs
                        .schedule_post_run_cleanup(self.session_id, retention_gen);
                    return Ok(None);
                }
            }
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
        let retention_gen = self
            .handle
            .slot
            .finish_with_terminal(terminal, outcome.clone(), at);
        self.publish_status(None, Some(outcome), at);
        self.runs
            .schedule_post_run_cleanup(self.session_id, retention_gen);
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
        self.runs.statuses.publish(SessionStatusSnapshot {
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
    use std::sync::Arc;
    use std::{env, fs};

    use futures::stream;
    use lemma_core::failure::internal;
    use lemma_core::{
        Adapter, ApiFormat, BoxEventStream, ModelCapabilities, ModelError, ModelRequest,
        ResolvedTurnPlan, StepParams, StopReason, StreamEvent,
    };
    use lemma_exec::tool::{CancelToken, LocalExecEnv, ToolRegistry};
    use lemma_proto::lemma::v1::failure::Kind;
    use lemma_store::db;
    use lemma_store::session::{MessageStatus, SessionService, read_parsed_log};
    use tokio::fs::File;
    use uuid::Uuid;

    use crate::agent::QueueDelivery;
    use crate::agent::branch_target::BranchTarget;
    use crate::agent::session_event::SessionEventKind;
    use crate::agent::session_runs::SessionRuns;
    use crate::agent::slot_state::QueuedTurn;
    use crate::agent::tool_runtime::ToolRuntime;

    use super::AgentLoop;

    #[derive(Debug)]
    struct TextAdapter;

    impl Adapter for TextAdapter {
        async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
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

    #[tokio::test]
    async fn a_log_write_failure_mid_turn_fails_the_turn_and_closes_it()
    -> Result<(), Box<dyn Error>> {
        let dir = env::temp_dir().join(format!("lemma-loop-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        let sessions = SessionService::new(db::in_memory().await?, &dir);
        let session = sessions.create(None).await?;
        let log_path = sessions.log_path(session.id);
        let runs: Arc<SessionRuns<TextAdapter>> = Arc::new(SessionRuns::default());
        let handle = runs.handle(session.id);
        let turn = QueuedTurn {
            user_message_id: Uuid::new_v4(),
            content: "hello".to_owned(),
            provider_id: Uuid::new_v4(),
            model: "m".to_owned(),
            delivery: QueueDelivery::FollowUp,
            adapter: TextAdapter,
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
            state.log = Some(File::open(&log_path).await?);
        }
        let tools = ToolRuntime::new(
            ToolRegistry::new(),
            LocalExecEnv::open(&dir, cancel.clone()).await?,
        );
        let agent_loop = AgentLoop::new(
            sessions.clone(),
            Arc::clone(&runs),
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
        assert!(
            matches!(
                &terminal,
                Some(SessionEventKind::TurnError { failure })
                    if matches!(failure.kind, Some(Kind::Internal(_)))
            ),
            "{terminal:?}"
        );
        let logged = read_parsed_log(&log_path).await?.messages;
        let statuses: Vec<_> = logged.iter().map(|message| message.status).collect();
        assert_eq!(
            statuses,
            [MessageStatus::Done, MessageStatus::Error],
            "the failed turn is closed once the log reopens: {logged:?}"
        );
        let Some(logged_failure) = logged[1].failure.clone() else {
            return Err("the failed reply keeps its cause".into());
        };
        assert_eq!(
            logged_failure.kind,
            internal(String::new()).kind,
            "the failure is internal: {logged:?}"
        );
        assert!(
            logged_failure.detail.starts_with("store error:"),
            "the failure cause is kept: {logged:?}"
        );
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
