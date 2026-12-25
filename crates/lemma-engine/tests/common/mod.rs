#![allow(dead_code, unused_imports, unused_macros)]

use std::error::Error;
use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use std::{env, fs, future};

use axum::Router;
use futures::{Stream, StreamExt, stream};
use lemma_ai::{BoxEventStream, Endpoint, LlmClient, ModelAdapter, ModelError, ModelRequest};
use lemma_core::wire::{
    CheckProviderRequest, CreateProviderRequest, FetchModelsRequest, Model, Reply, Request,
    Session, SessionListFrame, UpdateEnvironmentRequest, WatchFrame, WatchRequest,
};
use lemma_core::{
    ApiFormat, ContentBlock, Failure, FailureReason, Field, FieldRule, FieldViolation,
    ModelCapabilities, ParamDomain, ParamSpec, TextContent, TurnParams, WebSearchMode,
};
use lemma_engine::agent::{
    Agent, AgentError, InputDelivery, SendInputRequest, SessionEvent, SessionListChange,
};
use lemma_engine::{Engine, Watch};
use lemma_http::HttpTransport;
use lemma_provider::{CreateProviderInput, ModelRegistry, ProviderModel, ProviderService};
use lemma_session::{
    BranchTarget, Message as StoredMessage, SessionEntry, SessionLogWriter, SessionService,
};
use lemma_workspace::{EnvironmentError, EnvironmentService, HostShell, WorkspaceService};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tokio::time;
use uuid::Uuid;

pub(crate) async fn serve(router: Router) -> Result<String, Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move { axum::serve(listener, router).await });
    Ok(format!("http://{address}"))
}

pub(crate) struct DataDir(pub(crate) PathBuf);

impl DataDir {
    pub(crate) fn new() -> Self {
        Self(env::temp_dir().join(format!("lemma-engine-test-{}", Uuid::new_v4())))
    }
}

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// An engine over a temporary data directory that outlives it.
pub(crate) async fn open_engine() -> Result<(DataDir, Engine), Box<dyn Error>> {
    let dir = DataDir::new();
    let engine = Engine::open(&dir.0).await?;
    Ok((dir, engine))
}

/// The environment in `data_dir` with the shell every host has, whose syntax the scripted
/// commands use.
pub(crate) async fn default_environment(
    data_dir: &Path,
) -> Result<Arc<EnvironmentService>, EnvironmentError> {
    let environment = EnvironmentService::open(data_dir)?;
    let request = UpdateEnvironmentRequest {
        shell: Some(HostShell::default().id().to_owned()),
        extra_path: Vec::new(),
        variables: Vec::new(),
    };
    environment.update(&request).await?;
    Ok(Arc::new(environment))
}

/// An agent over the services of `data_dir` that runs commands in the shell every host has.
pub(crate) async fn open_agent(
    data_dir: &Path,
    sessions: SessionService,
    providers: Arc<ProviderService>,
) -> Result<Agent, Box<dyn Error>> {
    Ok(Agent::new(
        sessions,
        WorkspaceService::open(data_dir).await?,
        providers,
        default_environment(data_dir).await?,
        HttpTransport::new()?,
    ))
}

/// The next batch of a watch of the session list.
pub(crate) async fn next_list(watch: &Watch) -> SessionListFrame {
    match watch.next().await {
        Some(WatchFrame::WatchSessions(frame)) => frame,
        other => panic!("not a session list: {other:?}"),
    }
}

/// Every listed session, most recently updated first.
pub(crate) async fn list_sessions(engine: &Engine) -> Vec<Session> {
    match engine.watch(WatchRequest::WatchSessions) {
        Ok(watch) => next_list(&watch).await.sessions,
        Err(failure) => panic!("the watch was rejected: {failure:?}"),
    }
}

/// Waits until `changes` reports a session whose latest run has ended.
pub(crate) async fn until_idle(changes: &mut (impl Stream<Item = SessionListChange> + Unpin)) {
    while let Some(change) = changes.next().await {
        let mut rows = change.rows.iter();
        if rows.any(|row| row.active_message_id.is_none() && row.last_run.is_some()) {
            return;
        }
    }
}

/// The reply value of a call, whose `Reply` variant has the name of its `Request`.
macro_rules! call {
    ($engine:expr, $name:ident $(($request:expr))?) => {
        match $engine.call(Request::$name $(($request))?).await {
            Ok(Reply::$name(reply)) => reply,
            other => panic!("{} answered {other:?}", stringify!($name)),
        }
    };
}
pub(crate) use call;

pub(crate) fn rejected(reason: FailureReason) -> Failure {
    Failure::new(reason, String::new())
}

pub(crate) fn broken_fields(violations: Vec<(Field, FieldRule)>) -> Failure {
    let violations = violations
        .into_iter()
        .map(|(field, rule)| FieldViolation::new(field, rule))
        .collect();
    rejected(FailureReason::InvalidFields(violations))
}

pub(crate) fn assert_internal<R: Debug>(answer: &Result<R, Failure>, detail_prefix: &str) {
    assert!(
        matches!(
            answer,
            Err(Failure { reason: FailureReason::Internal, detail })
                if detail.starts_with(detail_prefix)
        ),
        "expected an internal failure `{detail_prefix}…`, got {answer:?}"
    );
}

/// Saves a provider whose vendor never answers, and counts the requests that arrive there and
/// that leave again.
pub(crate) struct SilentVendor {
    provider_id: String,
    arrived: Arc<Semaphore>,
    left: Arc<Semaphore>,
}

struct Departure(Arc<Semaphore>);

impl Drop for Departure {
    fn drop(&mut self) {
        self.0.add_permits(1);
    }
}

impl SilentVendor {
    pub(crate) async fn start(engine: &Engine) -> Result<Self, Box<dyn Error>> {
        let arrived = Arc::new(Semaphore::new(0));
        let left = Arc::new(Semaphore::new(0));
        let counted = (Arc::clone(&arrived), Arc::clone(&left));
        let router = Router::new().fallback(move || {
            counted.0.add_permits(1);
            let departure = Departure(Arc::clone(&counted.1));
            async move {
                let _departure = departure;
                future::pending::<()>().await;
            }
        });
        let provider = call!(
            engine,
            CreateProvider(CreateProviderRequest {
                identifier: "silent".to_owned(),
                name: String::new(),
                api_format: ApiFormat::OpenAiChatCompletions,
                base_url: serve(router).await?,
                api_key: "sk-1".to_owned(),
                api_path: String::new(),
                models_path: String::new(),
                models: vec![model("m")],
            })
        );
        Ok(Self {
            provider_id: provider.id,
            arrived,
            left,
        })
    }

    pub(crate) fn fetch_models(&self) -> Request {
        Request::FetchModels(FetchModelsRequest {
            id: self.provider_id.clone(),
        })
    }

    pub(crate) fn check(&self) -> Request {
        Request::CheckProvider(CheckProviderRequest {
            id: self.provider_id.clone(),
            model: "m".to_owned(),
        })
    }

    pub(crate) async fn request_arrived(&self) -> Result<(), Box<dyn Error>> {
        take_one(&self.arrived).await
    }

    pub(crate) async fn request_left(&self) -> Result<(), Box<dyn Error>> {
        take_one(&self.left).await
    }
}

async fn take_one(events: &Semaphore) -> Result<(), Box<dyn Error>> {
    let event = time::timeout(Duration::from_secs(5), events.acquire()).await??;
    event.forget();
    Ok(())
}

/// An enabled model without capabilities or parameters.
pub(crate) fn model(id: &str) -> Model {
    Model {
        id: id.to_owned(),
        name: String::new(),
        enabled: true,
        context_window: Some(128_000),
        vendor: String::new(),
        release_date: String::new(),
        capabilities: ModelCapabilities::default(),
        params: Vec::new(),
    }
}

pub(crate) fn param(key: &str, domain: ParamDomain) -> ParamSpec {
    ParamSpec {
        key: key.to_owned(),
        domain,
    }
}

pub(crate) fn flag(default_value: bool) -> ParamDomain {
    ParamDomain::Bool {
        default_value: Some(default_value),
    }
}

pub(crate) fn choice(values: &[&str], default_value: Option<&str>) -> ParamDomain {
    ParamDomain::Enum {
        values: values.iter().map(|&value| value.to_owned()).collect(),
        default_value: default_value.map(str::to_owned),
    }
}

pub(crate) fn text_block(text: &str) -> ContentBlock {
    ContentBlock::Text(TextContent {
        text: text.to_owned(),
    })
}

/// Messages of `session_id` replayed from its log, in append order.
pub(crate) async fn logged_messages(
    sessions: &SessionService,
    session_id: Uuid,
) -> Result<Vec<StoredMessage>, Box<dyn Error>> {
    let (_, messages, _) = SessionLogWriter::load(sessions.log_path(session_id)).await?;
    Ok(messages)
}

/// Events of `session_id` with `seq > after_seq`, flattened from the engine's watch frames.
pub(crate) fn watch_events(
    agent: &Agent,
    session_id: Uuid,
    after_seq: u64,
) -> Result<impl Stream<Item = SessionEvent> + Send + 'static + use<>, AgentError> {
    let frames = agent.watch_session_frames(session_id, after_seq, 0)?;
    Ok(frames.flat_map(|frame| stream::iter(frame.events)))
}

/// Appends `messages` to the log of `session_id` as an earlier engine run would have.
pub(crate) async fn append_logged(
    sessions: &SessionService,
    session_id: Uuid,
    messages: &[&StoredMessage],
) -> Result<(), Box<dyn Error>> {
    let (.., mut log) = SessionLogWriter::load(sessions.log_path(session_id)).await?;
    for &message in messages {
        log.append(&[SessionEntry::from(message)]).await?;
    }
    Ok(())
}

/// Answers the model calls of a test.
pub(crate) trait Script: Send + Sync + 'static {
    fn stream(
        &self,
        req: ModelRequest,
    ) -> impl Future<Output = Result<BoxEventStream, ModelError>> + Send;
}

/// Providers in `data_dir` whose model calls `script` answers.
pub(crate) fn scripted_providers(
    data_dir: &Path,
    script: impl Script,
) -> Result<Arc<ProviderService>, Box<dyn Error>> {
    let transport = HttpTransport::new()?;
    let script = Arc::new(script);
    let client = LlmClient::scripted(transport.clone(), move |_| {
        let script = Arc::clone(&script);
        ModelAdapter::scripted(move |request| {
            let script = Arc::clone(&script);
            async move { script.stream(request).await }
        })
    });
    let providers = ProviderService::open(data_dir, client, transport)?;
    Ok(Arc::new(providers))
}

pub(crate) struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Result<Self, Box<dyn Error>> {
        let dir = env::temp_dir().join(format!("lemma-agent-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub(crate) struct TestEnv {
    pub(crate) agent: Agent,
    pub(crate) sessions: SessionService,
    pub(crate) workspaces: WorkspaceService,
    pub(crate) session_id: Uuid,
    #[allow(dead_code)]
    pub(crate) provider_id: Uuid,
    data_dir: TempDir,
}

impl TestEnv {
    pub(crate) fn request(&self) -> SendInputRequest {
        SendInputRequest {
            session_id: self.session_id,
            provider_id: self.provider_id,
            model: "m".to_owned(),
            content: "hello".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Tool,
            params: TurnParams::ModelDefaults,
        }
    }

    #[allow(dead_code)]
    pub(crate) async fn run(&self, req: SendInputRequest) -> Result<Vec<SessionEvent>, AgentError> {
        let session_id = req.session_id;
        self.agent.send_input(req).await?;
        Ok(watch_events(&self.agent, session_id, 0)?.collect().await)
    }

    pub(crate) fn session_log(&self) -> PathBuf {
        self.sessions.log_path(self.session_id)
    }

    pub(crate) fn data_dir(&self) -> &Path {
        &self.data_dir.0
    }
}

pub(crate) async fn setup(
    script: impl Script,
    tool_calling: bool,
) -> Result<TestEnv, Box<dyn Error>> {
    setup_with_window(script, tool_calling, Some(128_000)).await
}

pub(crate) async fn setup_with_window(
    script: impl Script,
    tool_calling: bool,
    context_window: Option<u32>,
) -> Result<TestEnv, Box<dyn Error>> {
    let data_dir = TempDir::new()?;
    let sessions = SessionService::open(&data_dir.0).await?;
    let session_id = sessions.create(Vec::new()).await?.id;
    let workspaces = WorkspaceService::open(&data_dir.0).await?;
    let providers = scripted_providers(&data_dir.0, script)?;
    let provider_id = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiChatCompletions,
            identifier: format!("p-{}", Uuid::new_v4()),
            name: "Test".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![ProviderModel {
                id: "m".to_owned(),
                name: "m".to_owned(),
                enabled: true,
                context_window,
                vendor: String::new(),
                release_date: String::new(),
                capabilities: ModelCapabilities {
                    tools: tool_calling,
                    stream_include_usage: true,
                    ..Default::default()
                },
                params: vec![ParamSpec {
                    key: "enable_thinking".to_owned(),
                    domain: ParamDomain::Bool {
                        default_value: Some(true),
                    },
                }],
            }],
        })
        .await?
        .id;
    let agent = open_agent(&data_dir.0, sessions.clone(), providers).await?;
    Ok(TestEnv {
        agent,
        sessions,
        workspaces,
        session_id,
        provider_id,
        data_dir,
    })
}
