use std::env;
use std::fmt::Debug;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use lemma_core::Connector;
use lemma_exec::adapter::{HttpTransport, ReqwestTransport};
use lemma_exec::tool::{
    BashTool, CancelToken, LocalExecEnv, ReadFileTool, ToolRegistry, WriteFileTool,
};
use lemma_store::provider::ProviderService;
use lemma_store::session::{BranchTarget, Session, SessionService};
use tokio::fs;
use uuid::Uuid;

use crate::agent::agent_error::AgentError;
use crate::agent::agent_loop::AgentLoop;
use crate::agent::send_input::{
    InputDelivery, InputDisposition, QueueDelivery, SendInputRequest, SendInputResult,
};
use crate::agent::session_event::{SessionEventKind, SessionStatusSnapshot, TurnOutcome};
use crate::agent::session_runs::SessionRuns;
use crate::agent::slot_state::QueuedTurn;
use crate::agent::tool_runtime::ToolRuntime;
use crate::agent::web_tools::{self, PreparedWebBackends};

/// Dispatches user inputs, coordinates in-memory session trees and append logs,
/// streams session events and global statuses, and aborts active runs.
#[derive(Debug)]
pub struct Agent<C: Connector, T = ReqwestTransport> {
    pub(super) sessions: SessionService,
    providers: Arc<ProviderService<C>>,
    workspaces_dir: PathBuf,
    web_http: Option<T>,
    pub(super) runs: Arc<SessionRuns<C::Adapter>>,
}

impl<C: Connector, T: HttpTransport + Debug> Agent<C, T> {
    /// Creates the agent over the session and provider domains with production cache and grace limits.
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
            runs: Arc::new(SessionRuns::default()),
        }
    }

    /// Creates the agent with custom tree byte budget, retention grace, and reader coalescing window.
    #[must_use]
    pub fn with_limits(
        sessions: SessionService,
        providers: Arc<ProviderService<C>>,
        workspaces_dir: PathBuf,
        web_http: Option<T>,
        tree_budget_bytes: usize,
        grace_duration: Duration,
        coalesce_window: Duration,
    ) -> Self {
        Self {
            sessions,
            providers,
            workspaces_dir,
            web_http,
            runs: Arc::new(SessionRuns::with_limits(
                tree_budget_bytes,
                grace_duration,
                coalesce_window,
            )),
        }
    }

    /// Submits a user message to `req.session_id`, either starting a new
    /// background run when idle or queueing (`Steer` / `FollowUp`) onto the active run.
    ///
    /// # Errors
    ///
    /// [`AgentError`] when validation, provider binding, session lookup, branch
    /// resolution, or workspace initialization fails.
    pub async fn send_input(&self, req: SendInputRequest) -> Result<SendInputResult, AgentError> {
        if req.content.trim().is_empty() {
            return Err(AgentError::ContentRequired);
        }
        if req.model.trim().is_empty() {
            return Err(AgentError::ModelRequired);
        }
        let queue_delivery = match req.delivery {
            InputDelivery::Start => None,
            InputDelivery::Steer => Some(QueueDelivery::Steer),
            InputDelivery::FollowUp => Some(QueueDelivery::FollowUp),
        };
        let binding = self
            .providers
            .bind(
                req.provider_id,
                &req.model,
                req.web_search_mode,
                &req.params,
            )
            .await?;
        let web_backends =
            web_tools::load_web_backends(&self.providers, self.web_http.is_some()).await?;

        let handle = self.runs.handle(req.session_id);
        let mut tree_state = handle.tree_lock.lock().await;
        if tree_state.deleted {
            return Err(AgentError::SessionNotFound);
        }
        if handle.slot.is_running()
            && (queue_delivery.is_none() || !matches!(req.branch, BranchTarget::ActiveLeaf))
        {
            return Err(AgentError::SessionBusy);
        }

        let candidate = QueuedTurn {
            user_message_id: Uuid::new_v4(),
            content: req.content,
            provider_id: req.provider_id,
            model: req.model,
            delivery: queue_delivery.unwrap_or(QueueDelivery::FollowUp),
            adapter: binding.adapter,
            api_format: binding.api_format,
            plan: Box::new(binding.plan),
        };
        let initial = match queue_delivery {
            Some(_) => match handle.slot.try_enqueue(candidate) {
                Ok(result) => return Ok(result),
                Err(turn) => turn,
            },
            None => candidate,
        };

        let (session_meta, parent_id) = {
            let tree = handle
                .ensure_loaded(&mut tree_state, &self.sessions)
                .await?;
            let parent_id = tree.resolve_branch_parent(req.branch)?;
            (tree.meta.clone(), parent_id)
        };
        let cancel = CancelToken::new();
        let tools = session_tools(
            &self.workspaces_dir,
            &session_meta,
            &cancel,
            web_backends,
            self.web_http.as_ref(),
        )
        .await?;
        let prompt = system_prompt(tools.env.root());
        let user_message_id = initial.user_message_id;
        handle.slot.start_run(user_message_id, cancel.clone());
        drop(tree_state);

        self.runs.evict_over_budget();
        let (runs, loop_handle) = (Arc::clone(&self.runs), Arc::clone(&handle));
        let agent_loop = AgentLoop::new(
            self.sessions.clone(),
            Arc::clone(&runs),
            Arc::clone(&loop_handle),
            tools,
            req.session_id,
            prompt,
        );
        tokio::spawn(async move {
            if let Err(err) = agent_loop.run_session(initial, parent_id, &cancel).await {
                let (now, message) = (Utc::now(), err.to_string());
                let outcome = TurnOutcome::Error {
                    message: message.clone(),
                };
                let retention_gen = loop_handle.slot.finish_with_terminal(
                    SessionEventKind::TurnError { message },
                    outcome.clone(),
                    now,
                );
                runs.statuses.publish(SessionStatusSnapshot {
                    session_id: req.session_id,
                    active_message_id: None,
                    last_outcome: Some(outcome),
                    updated_at: now,
                });
                runs.schedule_post_run_cleanup(req.session_id, retention_gen);
            }
        });
        Ok(SendInputResult {
            message_id: user_message_id,
            disposition: InputDisposition::Started,
        })
    }
}

async fn session_tools<T: HttpTransport + Debug>(
    workspaces_dir: &Path,
    session: &Session,
    cancel: &CancelToken,
    web_backends: PreparedWebBackends,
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
    web_tools::mount_web_tools(&mut registry, web_backends, web_http, cancel);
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
