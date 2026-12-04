use std::env;
use std::fmt::Debug;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Utc;
use futures::Stream;
use tokio::fs;
use uuid::Uuid;

use crate::adapter::{DeepSeekWebBackend, ExaWebBackend, HttpTransport, NativeWebBackend, ReqwestTransport};
use crate::agent::{AgentError, AgentLoop, LoopError, RunningTurns, TurnEvent, TurnInput};
use crate::model::{Connector, ContentBlock, Message, TextContent};
use crate::provider::{ProviderBinding, ProviderError, ProviderService, WebFunction, WebProviderKind};
use crate::session::{BranchTarget, LastModel, SessionService};
use crate::tool::{CancelToken, LocalExecEnv, Tool, WebFetchBackend, WebFetchTool, WebSearchBackend, WebSearchTool};

/// What a user asks one turn to do.
#[derive(Debug)]
pub struct TurnRequest {
    pub session_id: Uuid,
    pub provider_id: Uuid,
    pub model: String,
    pub content: String,
    /// Where the user message joins the message tree.
    pub branch: BranchTarget,
}

/// Starts, resumes, and aborts turns. A session's tools run in the directory the session is bound to, or else in
/// `<workspaces_dir>/<session id>`, and the model is told the directory, the operating system, and the shell.
#[derive(Debug)]
pub struct Agent<C, T = ReqwestTransport> {
    sessions: SessionService,
    providers: Arc<ProviderService<C>>,
    workspaces_dir: PathBuf,
    /// The transport of the web tools.
    web_http: T,
    pub(crate) running: Arc<RunningTurns>,
}

impl<C: Connector, T: HttpTransport + Debug> Agent<C, T> {
    #[must_use]
    pub fn new(
        sessions: SessionService,
        providers: Arc<ProviderService<C>>,
        workspaces_dir: PathBuf,
        web_http: T,
    ) -> Self {
        Self { sessions, providers, workspaces_dir, web_http, running: Arc::default() }
    }

    /// Validates `req`, spawns the turn, and returns a live stream of its events from the first. Dropping the
    /// stream leaves the turn running; a failure after startup ends the stream with [`TurnEvent::TurnFailed`].
    ///
    /// # Errors
    ///
    /// The [`AgentError`] that keeps the turn from starting.
    pub async fn start(
        &self,
        req: TurnRequest,
    ) -> Result<impl Stream<Item = TurnEvent> + Send + 'static + use<C, T>, AgentError> {
        if req.content.trim().is_empty() {
            return Err(AgentError::ContentRequired);
        }
        if req.model.trim().is_empty() {
            return Err(AgentError::ModelRequired);
        }
        let user_message_id = Uuid::new_v4();
        let claim = self.running.claim(req.session_id, user_message_id).ok_or(AgentError::SessionBusy)?;
        let (session, parent_id, previous_api_format) =
            self.sessions.resolve_branch_parent(req.session_id, req.branch).await?;
        let ProviderBinding { adapter, api_format, tool_calling } =
            self.providers.bind(req.provider_id, &req.model, previous_api_format).await?;

        let cancel = CancelToken::new();
        let env = match &session.directory {
            Some(directory) => LocalExecEnv::open(Path::new(directory), cancel.clone())
                .await
                .map_err(|_| AgentError::DirectoryNotFound(directory.clone()))?,
            None => open_workspace(&self.workspaces_dir.join(session.id.to_string()), &cancel)
                .await
                .map_err(|e| AgentError::Workspace(e.to_string()))?,
        };
        let mut tools = vec![Tool::ReadFile, Tool::WriteFile, Tool::Bash];
        add_web_tools(&mut tools, &self.providers, &self.web_http).await?;
        let system_prompt = format!(
            "Your working directory is {}. The operating system is {}. The bash tool runs \
             commands in {}, starting in the working directory.",
            env.root().display(),
            env::consts::OS,
            LocalExecEnv::SHELL,
        );
        let input = TurnInput {
            session_id: req.session_id,
            user_message_id,
            parent_id,
            user_message: Message::User { content: vec![ContentBlock::Text(TextContent { text: req.content })] },
            model: LastModel { provider_id: req.provider_id, model: req.model },
            api_format,
            tool_calling,
            system_prompt: Some(system_prompt),
        };
        let agent_loop = AgentLoop::new(self.sessions.clone(), adapter, tools, env);
        let events = claim.start(cancel.clone());
        tokio::spawn(async move {
            match agent_loop.run_turn(input, &|event| claim.push(event), &cancel).await {
                Ok(()) | Err(LoopError::Model(_)) => {}
                Err(error) => claim.push(TurnEvent::TurnFailed { message: error.to_string(), at: Utc::now() }),
            }
        });
        Ok(events)
    }

    /// Replays the events of the turn started by `message_id` from `offset` and follows it, or `None` when no such
    /// turn runs.
    #[must_use]
    pub fn resume(
        &self,
        message_id: Uuid,
        offset: usize,
    ) -> Option<impl Stream<Item = TurnEvent> + Send + 'static + use<C, T>> {
        self.running.resume(message_id, offset)
    }

    /// Cancels the turn started by `message_id`; unknown ids are ignored.
    pub fn abort(&self, message_id: Uuid) {
        self.running.abort(message_id);
    }
}

async fn open_workspace(workspace: &Path, cancel: &CancelToken) -> io::Result<LocalExecEnv> {
    fs::create_dir_all(workspace).await?;
    LocalExecEnv::open(workspace, cancel.clone()).await
}

/// Adds the web tools whose function has an enabled backend, with the backends in rank order.
async fn add_web_tools<C: Connector, T: HttpTransport + Debug>(
    tools: &mut Vec<Tool>,
    providers: &ProviderService<C>,
    transport: &T,
) -> Result<(), ProviderError> {
    let mut search: Vec<Box<dyn WebSearchBackend>> = Vec::new();
    for backend in providers.web_backends(WebFunction::Search).await? {
        let (base_url, api_key, transport) = (backend.base_url, backend.api_key, transport.clone());
        // Native cannot search, so a search backend is Exa or DeepSeek.
        if backend.kind == WebProviderKind::Exa {
            search.push(Box::new(ExaWebBackend::new(base_url, api_key, transport)));
        } else {
            search.push(Box::new(DeepSeekWebBackend::new(base_url, api_key, transport)));
        }
    }
    let mut fetch: Vec<Box<dyn WebFetchBackend>> = Vec::new();
    for backend in providers.web_backends(WebFunction::Fetch).await? {
        let (base_url, api_key, transport) = (backend.base_url, backend.api_key, transport.clone());
        fetch.push(match backend.kind {
            WebProviderKind::Native => Box::new(NativeWebBackend::new(transport)),
            WebProviderKind::Exa => Box::new(ExaWebBackend::new(base_url, api_key, transport)),
            WebProviderKind::DeepSeek => Box::new(DeepSeekWebBackend::new(base_url, api_key, transport)),
        });
    }
    if !search.is_empty() {
        tools.push(Tool::WebSearch(WebSearchTool::new(search)));
    }
    if !fetch.is_empty() {
        tools.push(Tool::WebFetch(WebFetchTool::new(fetch)));
    }
    Ok(())
}
