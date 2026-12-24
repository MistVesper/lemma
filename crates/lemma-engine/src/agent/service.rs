use std::env;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lemma_core::Connector;
use lemma_exec::adapter::ReqwestTransport;
use lemma_exec::tool::{
    BashTool, CancelToken, LocalExecEnv, ReadFileTool, ToolRegistry, WriteFileTool,
};
use lemma_store::provider::ProviderService;
use lemma_store::session::{Session, SessionService};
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
pub struct Agent<C: Connector> {
    pub(super) sessions: SessionService,
    providers: Arc<ProviderService<C>>,
    web_http: ReqwestTransport,
    pub(super) open_sessions: Arc<OpenSessions<C::Adapter>>,
}

impl<C: Connector> Agent<C> {
    /// Creates the agent over the session and provider domains, listing the stored sessions.
    #[must_use]
    pub fn new(
        sessions: SessionService,
        providers: Arc<ProviderService<C>>,
        web_http: ReqwestTransport,
    ) -> Self {
        let open_sessions = Arc::new(OpenSessions::new(sessions.clone()));
        Self {
            sessions,
            providers,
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
    /// resolution, workspace initialization, or the user message append fails.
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
                req.provider_id,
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
            &self.sessions,
            &session,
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
                provider_id: req.provider_id,
                model: req.model,
                adapter: binding.adapter,
                api_format: binding.api_format,
                context_window: binding.context_window,
                plan: binding.plan,
            }),
            delivery: req.delivery,
            branch: req.branch,
            cancel: cancel.clone(),
        };
        let open_sessions = Arc::clone(&self.open_sessions);
        let handle = open_sessions.open(req.session_id)?;
        detached(async move {
            let disposition = handle.send(input, &open_sessions).await?;
            if disposition == InputDisposition::Started {
                let run = SessionRun {
                    handle,
                    system_prompt: system_prompt(tools.env.roots()),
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
    sessions: &SessionService,
    session: &Session,
    cancel: &CancelToken,
    web_backends: PreparedWebBackends,
    web_http: &ReqwestTransport,
) -> Result<ToolRuntime<LocalExecEnv>, AgentError> {
    let env = open_env(sessions, session, cancel).await?;
    let mut registry = ToolRegistry::new();
    registry.register(ReadFileTool);
    registry.register(WriteFileTool);
    registry.register(BashTool);
    web_tools::mount_web_tools(&mut registry, web_backends, web_http, cancel);
    Ok(ToolRuntime::new(registry, env))
}

/// The environment of the directories `session` is bound to, or of its generated workspace.
/// Bound directories are resolved again, which names the one that has gone missing.
async fn open_env(
    sessions: &SessionService,
    session: &Session,
    cancel: &CancelToken,
) -> Result<LocalExecEnv, AgentError> {
    if session.directories.is_empty() {
        let workspace = sessions.workspace_path(session.id);
        return open_workspace(&workspace, sessions.data_dir(), cancel)
            .await
            .map_err(|e| AgentError::Workspace(e.to_string()));
    }
    let directories = sessions.normalize_directories(&session.directories).await?;
    LocalExecEnv::open(&directories, Some(sessions.data_dir()), cancel.clone())
        .await
        .map_err(|e| AgentError::DirectoryNotFound(e.to_string()))
}

async fn open_workspace(
    workspace: &Path,
    data_dir: &Path,
    cancel: &CancelToken,
) -> io::Result<LocalExecEnv> {
    fs::create_dir_all(workspace).await?;
    LocalExecEnv::open(&[workspace], Some(data_dir), cancel.clone()).await
}

fn system_prompt(directories: &[PathBuf]) -> String {
    let directories: Vec<_> = directories
        .iter()
        .map(|directory| directory.display().to_string())
        .collect();
    format!(
        "Your working directories are {}. The operating system is {}. The bash tool runs \
         commands in {}, starting in the working directory.",
        directories.join(", "),
        env::consts::OS,
        LocalExecEnv::SHELL,
    )
}
