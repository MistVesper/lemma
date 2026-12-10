use std::env;
use std::fmt::Debug;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use futures::Stream;
use lemma_adapter::{HttpTransport, ReqwestTransport};
use lemma_model::Connector;
use lemma_provider::ProviderService;
use lemma_session::{BranchTarget, Session, SessionService};
use lemma_tool::{BashTool, CancelToken, LocalExecEnv, ReadFileTool, ToolRegistry, WriteFileTool};
use tokio::fs;
use uuid::Uuid;

use crate::agent_error::AgentError;
use crate::agent_loop::AgentLoop;
use crate::send_input::{
    InputDelivery, InputDisposition, QueueDelivery, SendInputRequest, SendInputResult,
};
use crate::session_event::{SessionEvent, SessionEventKind};
use crate::session_runs::SessionRuns;
use crate::session_slot::{QueuedTurn, TurnRequests};
use crate::tool_runtime::{ToolRuntime, WebToolFilter};
use crate::web_tools;

/// Dispatches user inputs, watches session event streams, and aborts active
/// session runs.
///
/// A session's tools (`read_file`, `write_file`, `bash`) run in the directory
/// the session is bound to, or else in `<workspaces_dir>/<session id>`, and
/// the model is told the directory, the operating system, and the shell.
#[derive(Debug)]
pub struct Agent<C: Connector, T = ReqwestTransport> {
    sessions: SessionService,
    providers: Arc<ProviderService<C>>,
    workspaces_dir: PathBuf,
    web_http: Option<T>,
    runs: SessionRuns<C::Adapter>,
}

impl<C: Connector, T: HttpTransport + Debug> Agent<C, T> {
    /// Creates the agent over the session and provider domains.
    #[must_use]
    pub fn new(
        sessions: SessionService,
        providers: Arc<ProviderService<C>>,
        workspaces_dir: PathBuf,
        web_http: Option<T>,
    ) -> Self {
        Self {
            sessions,
            providers,
            workspaces_dir,
            web_http,
            runs: SessionRuns::default(),
        }
    }

    /// Submits a user message to `req.session_id`, either starting a new
    /// background run when the session is idle or queueing it (`Steer` /
    /// `FollowUp`) onto the active run.
    ///
    /// # Errors
    ///
    /// [`AgentError::ContentRequired`] or [`AgentError::ModelRequired`] for
    /// blank content or model, [`AgentError::SessionBusy`] when the session is
    /// already running and `req.delivery` is [`InputDelivery::Start`] or
    /// `req.branch` is not [`BranchTarget::ActiveLeaf`],
    /// [`AgentError::ProviderNotFound`] when the provider is absent,
    /// [`AgentError::Provider`] when binding it fails,
    /// [`AgentError::SessionNotFound`] when the session is absent,
    /// [`AgentError::MessageNotFound`] or [`AgentError::InvalidBranchPoint`]
    /// when the branch target is missing or invalid, [`AgentError::Store`] when
    /// the session store fails, [`AgentError::DirectoryNotFound`] when the
    /// session's bound directory is gone, and [`AgentError::Workspace`] when
    /// the generated workspace cannot be created.
    pub async fn send_input(&self, req: SendInputRequest) -> Result<SendInputResult, AgentError> {
        if req.content.trim().is_empty() {
            return Err(AgentError::ContentRequired);
        }
        if req.model.trim().is_empty() {
            return Err(AgentError::ModelRequired);
        }
        let slot = self.runs.slot(req.session_id);
        let _guard = slot.input_lock.lock().await;

        let queue_delivery = match req.delivery {
            InputDelivery::Start => None,
            InputDelivery::Steer => Some(QueueDelivery::Steer),
            InputDelivery::FollowUp => Some(QueueDelivery::FollowUp),
        };
        if slot.is_running()
            && (queue_delivery.is_none() || !matches!(req.branch, BranchTarget::ActiveLeaf))
        {
            return Err(AgentError::SessionBusy);
        }

        let (session, parent_id, _) = self
            .sessions
            .resolve_branch_parent(req.session_id, req.branch)
            .await?;
        let binding = self
            .providers
            .bind(
                req.provider_id,
                &req.model,
                req.web_search_mode,
                &req.options,
            )
            .await?;
        let candidate = QueuedTurn {
            user_message_id: Uuid::new_v4(),
            content: req.content,
            provider_id: req.provider_id,
            model: req.model,
            delivery: queue_delivery.unwrap_or(QueueDelivery::FollowUp),
            adapter: binding.adapter,
            api_format: binding.api_format,
            tool_calling: binding.tool_calling,
            thinking_enabled: binding.thinking_enabled,
            web_tools: WebToolFilter {
                search: binding.local_web_search,
                fetch: binding.local_web_fetch,
            },
            requests: Box::new(TurnRequests {
                openai_chat: binding.openai_chat,
                openai_responses: binding.openai_responses,
                anthropic: binding.anthropic,
                gemini: binding.gemini,
            }),
        };
        let initial = match queue_delivery {
            Some(_) => match slot.try_enqueue(candidate) {
                Ok(result) => return Ok(result),
                Err(turn) => turn,
            },
            None => candidate,
        };

        let cancel = CancelToken::new();
        let tools = session_tools(
            &self.workspaces_dir,
            &session,
            &cancel,
            &self.providers,
            self.web_http.as_ref(),
        )
        .await?;
        let prompt = system_prompt(tools.env.root());
        let user_message_id = initial.user_message_id;
        slot.start_run(user_message_id, initial.api_format, cancel.clone());
        let agent_loop = AgentLoop::new(self.sessions.clone(), tools, req.session_id, prompt);
        let run_slot = Arc::clone(&slot);
        tokio::spawn(async move {
            if let Err(err) = agent_loop
                .run_session(initial, parent_id, &run_slot, &cancel)
                .await
            {
                run_slot.finish_with_terminal(
                    SessionEventKind::TurnError {
                        message: err.to_string(),
                    },
                    Utc::now(),
                );
            }
        });
        Ok(SendInputResult {
            message_id: user_message_id,
            disposition: InputDisposition::Started,
        })
    }

    /// Replays events of the active or latest run on `session_id` with
    /// `seq > after_seq`, following live events while a run is active and
    /// closing cleanly once the session is idle.
    ///
    /// # Errors
    ///
    /// [`AgentError::SessionNotFound`] when `session_id` does not exist and
    /// [`AgentError::Store`] when reading `session_index` fails.
    pub async fn watch_session(
        &self,
        session_id: Uuid,
        after_seq: u64,
    ) -> Result<impl Stream<Item = SessionEvent> + Send + 'static + use<C, T>, AgentError> {
        self.sessions
            .find(session_id)
            .await?
            .ok_or(AgentError::SessionNotFound)?;
        Ok(self.runs.watch(session_id, after_seq))
    }

    /// Clears pending steer and follow-up queues and cancels any active run on
    /// `session_id`; idle or unknown sessions are ignored.
    pub fn abort_session(&self, session_id: Uuid) {
        self.runs.abort(session_id);
    }

    /// User message ID of the turn currently running on `session_id`, if any.
    #[must_use]
    pub fn active_message_id(&self, session_id: Uuid) -> Option<Uuid> {
        self.runs.active_message_id(session_id)
    }

    /// Removes retained run state for a deleted session.
    pub fn remove_session(&self, session_id: Uuid) {
        self.runs.remove(session_id);
    }
}

async fn session_tools<C: Connector, T: HttpTransport + Debug>(
    workspaces_dir: &Path,
    session: &Session,
    cancel: &CancelToken,
    providers: &ProviderService<C>,
    web_http: Option<&T>,
) -> Result<ToolRuntime<LocalExecEnv>, AgentError> {
    let env = match &session.directory {
        Some(directory) => LocalExecEnv::open(Path::new(directory), cancel.clone())
            .await
            .map_err(|_| AgentError::DirectoryNotFound(directory.clone()))?,
        None => open_workspace(&workspaces_dir.join(session.id.to_string()), cancel)
            .await
            .map_err(|e| AgentError::Workspace(e.to_string()))?,
    };
    let mut registry = ToolRegistry::new();
    registry.register(ReadFileTool);
    registry.register(WriteFileTool);
    registry.register(BashTool);
    if let Some(transport) = web_http {
        web_tools::register_web_tools(&mut registry, providers, transport).await?;
    }
    Ok(ToolRuntime::new(registry, env))
}

async fn open_workspace(workspace: &Path, cancel: &CancelToken) -> io::Result<LocalExecEnv> {
    fs::create_dir_all(workspace).await?;
    LocalExecEnv::open(workspace, cancel.clone()).await
}

fn system_prompt(directory: &Path) -> String {
    format!(
        "Your working directory is {}. The operating system is {}. The bash tool runs \
         commands in {}, starting in the working directory.",
        directory.display(),
        env::consts::OS,
        LocalExecEnv::SHELL,
    )
}
