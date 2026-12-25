use std::sync::Arc;

use chrono::Utc;
use lemma_core::{Adapter, Failure, FailureReason, ToolCall};
use lemma_exec::tool::{CancelToken, ExecEnv};
use lemma_store::session::{Message as StoredMessage, SessionError};
use uuid::Uuid;

use crate::agent::context_limit;
use crate::agent::history;
use crate::agent::session_event::SessionEventKind;
use crate::agent::session_handle::SessionHandle;
use crate::agent::stream;
use crate::agent::tool_runtime::ToolRuntime;
use crate::agent::transition::{self, Input};
use crate::agent::turn::Turn;
use crate::agent::work::Work;

/// Never changes within a session, so that the provider's prompt cache holds; what can change
/// is recorded with the user messages.
const SYSTEM_PROMPT: &str = "Your tools work in the directories of the session. An \
    <environment_context> block accompanies a user message whenever its content has changed: \
    the directories one per line, the operating system, the shell that runs the commands of \
    the shell tool, and the current date and time zone. The latest block applies. With one \
    directory, relative paths and commands start there. With several, pass absolute paths to \
    the file tools and an absolute workdir to the shell tool.";

/// Performs the work of one session run outside the session lock and reports each result
/// back. Every turn of the run shares its tools.
#[derive(Debug)]
pub(crate) struct SessionRun<E, A> {
    pub(crate) handle: Arc<SessionHandle<A>>,
    pub(crate) tools: ToolRuntime<E>,
    pub(crate) cancel: CancelToken,
    pub(crate) shutdown: CancelToken,
}

impl<E: ExecEnv, A: Adapter + 'static> SessionRun<E, A> {
    /// Works until the run ends. Engine shutdown cancels the work in flight at once.
    pub(crate) async fn run(self) {
        let work = self.work();
        tokio::pin!(work);
        tokio::select! {
            biased;
            () = self.shutdown.cancelled() => {
                self.cancel.cancel_immediate();
                work.await;
            }
            () = &mut work => {}
        }
    }

    async fn work(&self) {
        if let Err(failure) = self.work_until_end().await {
            self.handle.fail(failure).await;
        }
    }

    async fn work_until_end(&self) -> Result<(), Failure> {
        let mut next = self.handle.first_work().await;
        while let Some(work) = next.map_err(|err| internal(&err))? {
            let input = self.perform(work).await?;
            next = self.handle.settle(input).await;
        }
        Ok(())
    }

    async fn perform(&self, work: Work<A>) -> Result<Input, Failure> {
        if self.cancel.is_cancelled() {
            return Ok(Input::Stopped);
        }
        match work {
            Work::Model {
                turn,
                parent_id,
                step,
                context,
            } => self.run_step(&turn, parent_id, step, &context).await,
            Work::Tool { block_index, call } => Ok(self.run_tool(block_index, call).await),
        }
    }

    async fn run_step(
        &self,
        turn: &Turn<A>,
        parent_id: Uuid,
        step: u32,
        context: &[Arc<StoredMessage>],
    ) -> Result<Input, Failure> {
        let messages = history::for_model(
            context,
            turn.provider_id,
            &turn.model,
            turn.plan.tool_calling,
            turn.plan.thinking_enabled,
        );
        let request = turn.model_request(
            self.handle.session_id,
            step,
            SYSTEM_PROMPT,
            messages,
            self.tools.specs(turn.plan.tool_calling, turn.web_tools()),
        );
        let over_context = turn
            .context_window
            .and_then(|window| context_limit::over_context(&request, window));
        if let Some(failure) = over_context {
            return Err(failure);
        }
        let (message_id, started_at) = (Uuid::new_v4(), Utc::now());
        self.handle.emit(
            started_at,
            SessionEventKind::StepStarted {
                message_id,
                parent_id,
                provider_id: turn.provider_id,
                model: turn.model.clone(),
            },
        );
        let outcome = stream::run_stream(
            &turn.adapter,
            request,
            turn.plan.tool_calling,
            &|at, kind| self.handle.emit(at, kind),
            &self.cancel,
        )
        .await;
        Ok(Input::StepFinished {
            message_id,
            started_at,
            outcome,
        })
    }

    async fn run_tool(&self, block_index: u32, call: ToolCall) -> Input {
        let started_at = Utc::now();
        self.handle.emit(
            started_at,
            transition::tool_call_started(block_index, &call),
        );
        let outcome = self
            .tools
            .run(&call, &|chunk| {
                self.handle.emit(
                    Utc::now(),
                    SessionEventKind::ToolCallUpdated {
                        call_id: call.id.clone(),
                        output_delta: chunk.to_owned(),
                    },
                );
            })
            .await;
        Input::ToolFinished {
            call,
            started_at,
            outcome,
        }
    }
}

/// The failure a session log or tree error ends the turn with; no user can fix either.
fn internal(err: &SessionError) -> Failure {
    let detail = match err {
        SessionError::Missing(_) => err.to_string(),
        SessionError::TitleRequired
        | SessionError::NotFound
        | SessionError::MessageNotFound
        | SessionError::InvalidBranchPoint
        | SessionError::DirectoryNotFound(_)
        | SessionError::DataDirForbidden(_)
        | SessionError::InvalidWorkspaceName(_)
        | SessionError::WorkspaceNotFound
        | SessionError::WorkspaceInUse
        | SessionError::Store(_) => format!("store error: {err}"),
    };
    Failure::new(FailureReason::Internal, detail)
}
