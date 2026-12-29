use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use lemma_core::wire::Environment;
use lemma_http::HttpTransport;
use lemma_provider::ProviderService;
use lemma_session::{Session, SessionService};
use lemma_tool::{ReadFileTool, ShellTool, ToolRegistry, WriteFileTool};
use lemma_workspace::{
    CancelToken, EnvironmentService, HostPlaces, LocalExecEnv, WorkspaceService,
};
use tokio::fs;
use uuid::Uuid;

use crate::agent::agent_error::AgentError;
use crate::agent::detached::detached;
use crate::agent::open_sessions::OpenSessions;
use crate::agent::send_input::{InputDisposition, SendInputRequest, SendInputResult};
use crate::agent::session_run::SessionRun;
use crate::agent::tool_runtime::ToolRuntime;
use crate::agent::transition::UserInput;
use crate::agent::turn::Turn;
use crate::agent::web_tools::{self, PreparedWebBackends};

/// Dispatches user inputs, coordinates in-memory session trees and append logs,
/// streams session events and the session list, and aborts active runs.
#[derive(Debug)]
pub struct Agent {
    pub(super) sessions: SessionService,
    pub(super) workspaces: WorkspaceService,
    providers: Arc<ProviderService>,
    environment: Arc<EnvironmentService>,
    web_http: HttpTransport,
    pub(super) open_sessions: Arc<OpenSessions>,
}

impl Agent {
    /// Creates the agent over the session, workspace, provider, and execution environment domains,
    /// listing the stored sessions.
    #[must_use]
    pub fn new(
        sessions: SessionService,
        workspaces: WorkspaceService,
        providers: Arc<ProviderService>,
        environment: Arc<EnvironmentService>,
        web_http: HttpTransport,
    ) -> Self {
        let open_sessions = Arc::new(OpenSessions::new(sessions.clone()));
        Self {
            sessions,
            workspaces,
            providers,
            environment,
            web_http,
            open_sessions,
        }
    }

    /// Submits a user message to `req.session_id`, either starting a new
    /// background run when idle or queueing (`Steer` / `FollowUp`) onto the active run.
    ///
    /// Provider binding and the session's tools are prepared before the session
    /// lock; under it the run state and the branch target are checked, and a started
    /// turn's user message is appended to the log before the call returns.
    ///
    /// # Errors
    ///
    /// [`AgentError`] when validation, provider binding, session lookup, branch
    /// resolution, creation of a generated directory, or the user message append fails.
    pub async fn send_input(&self, req: SendInputRequest) -> Result<SendInputResult, AgentError> {
        if req.content.trim().is_empty() {
            return Err(AgentError::ContentRequired);
        }
        if req.model.trim().is_empty() {
            return Err(AgentError::ModelRequired);
        }
        let binding = self
            .providers
            .bind(
                &req.endpoint_id,
                &req.model,
                req.web_search_mode,
                &req.params,
            )
            .await?;
        let web_backends = web_tools::load_web_backends(&self.providers).await;
        let session = self
            .sessions
            .find(req.session_id)
            .ok_or(AgentError::SessionNotFound)?;
        let cancel = CancelToken::new();
        let tools = session_tools(
            &self.workspaces,
            &session,
            self.environment.get().await,
            &cancel,
            web_backends,
            &self.web_http,
        )
        .await?;

        let message_id = Uuid::new_v4();
        let input = UserInput {
            turn: Arc::new(Turn {
                message_id,
                content: req.content,
                endpoint_id: req.endpoint_id,
                model: req.model,
                adapter: binding.adapter,
                api_format: binding.api_format,
                context_window: binding.context_window,
                plan: binding.plan,
            }),
            delivery: req.delivery,
            branch: req.branch,
            directories: directory_names(tools.env.roots()),
            shell: tools.env.shell().id(),
            cancel: cancel.clone(),
        };
        let open_sessions = Arc::clone(&self.open_sessions);
        let handle = open_sessions.open(req.session_id)?;
        detached(async move {
            let disposition = handle.send(input, &open_sessions).await?;
            if disposition == InputDisposition::Started {
                let run = SessionRun {
                    handle,
                    tools,
                    cancel,
                    shutdown: open_sessions.shutdown.clone(),
                };
                tokio::spawn(run.run());
            }
            Ok(SendInputResult {
                message_id,
                disposition,
            })
        })
        .await
    }
}

async fn session_tools(
    workspaces: &WorkspaceService,
    session: &Session,
    environment: Environment,
    cancel: &CancelToken,
    web_backends: PreparedWebBackends,
    web_http: &HttpTransport,
) -> Result<ToolRuntime<LocalExecEnv>, AgentError> {
    let env = open_env(workspaces, session, environment, cancel).await?;
    let mut registry = ToolRegistry::new();
    registry.register(ReadFileTool);
    registry.register(WriteFileTool);
    registry.register(ShellTool);
    web_tools::mount_web_tools(&mut registry, web_backends, web_http, cancel);
    Ok(ToolRuntime::new(registry, env))
}

/// The execution environment over the directories `session` is bound to, or over its scratch
/// directory. Bound directories are resolved again, which names the one that has gone missing.
async fn open_env(
    workspaces: &WorkspaceService,
    session: &Session,
    environment: Environment,
    cancel: &CancelToken,
) -> Result<LocalExecEnv, AgentError> {
    let not_created = |e: io::Error| AgentError::GeneratedDirectory(e.to_string());
    let roots: Vec<PathBuf> = if session.directories.is_empty() {
        let scratch = workspaces.scratch_path(session.id);
        fs::create_dir_all(&scratch).await.map_err(not_created)?;
        vec![scratch]
    } else {
        let bound = workspaces
            .normalize_directories(&session.directories)
            .await?;
        bound.into_iter().map(PathBuf::from).collect()
    };
    let environment =
        lemma_workspace::command_environment(environment, &roots, workspaces, HostPlaces::detect())
            .await
            .map_err(not_created)?;
    let data_dir = Some(workspaces.data_dir());
    LocalExecEnv::open(&roots, data_dir, environment, cancel.clone())
        .await
        .map_err(|e| AgentError::DirectoryNotFound(e.to_string()))
}

fn directory_names(directories: &[PathBuf]) -> Arc<[String]> {
    directories
        .iter()
        .map(|directory| directory.display().to_string())
        .collect()
}
