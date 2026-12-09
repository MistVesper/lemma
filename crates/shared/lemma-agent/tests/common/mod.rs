use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use uuid::Uuid;

use lemma_agent::{
    Agent, AgentError, BranchTarget, InputDelivery, RequestOptions, SendInputRequest, SessionEvent,
    WebSearchMode,
};
use lemma_model::{
    Adapter, ApiFormat, BoxEventStream, Connector, Endpoint, ModelError, ModelRequest,
    OpenaiBoolFeature, OpenaiChatFeatures,
};
use lemma_provider::{CreateProviderInput, ModelFeatures, ProviderModel, ProviderService};
use lemma_session::SessionService;
use sqlx::SqlitePool;

#[derive(Debug)]
pub(crate) struct SharedAdapter<A>(Arc<A>);

impl<A: Adapter + 'static> Adapter for SharedAdapter<A> {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        self.0.stream(req).await
    }
}

#[derive(Debug)]
pub(crate) struct SharedConnector<A>(Arc<A>);

impl<A: Adapter + 'static> Connector for SharedConnector<A> {
    type Adapter = SharedAdapter<A>;

    fn connect(&self, _endpoint: Endpoint) -> SharedAdapter<A> {
        SharedAdapter(Arc::clone(&self.0))
    }

    async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        Ok(Vec::new())
    }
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

pub(crate) struct TestEnv<A: Adapter + 'static> {
    pub(crate) agent: Agent<SharedConnector<A>>,
    pub(crate) sessions: SessionService,
    pub(crate) session_id: Uuid,
    #[allow(dead_code)]
    pub(crate) provider_id: Uuid,
    data_dir: TempDir,
}

impl<A: Adapter + 'static> TestEnv<A> {
    pub(crate) fn request(&self) -> SendInputRequest {
        SendInputRequest {
            session_id: self.session_id,
            provider_id: self.provider_id,
            model: "m".to_owned(),
            content: "hello".to_owned(),
            delivery: InputDelivery::Start,
            branch: BranchTarget::ActiveLeaf,
            web_search_mode: WebSearchMode::Unspecified,
            options: RequestOptions::None,
        }
    }

    #[allow(dead_code)]
    pub(crate) async fn run(&self, req: SendInputRequest) -> Result<Vec<SessionEvent>, AgentError> {
        use futures::StreamExt;

        let session_id = req.session_id;
        self.agent.send_input(req).await?;
        Ok(self
            .agent
            .watch_session(session_id, 0)
            .await?
            .collect()
            .await)
    }

    #[allow(dead_code)]
    pub(crate) fn session_log(&self) -> PathBuf {
        self.data_dir
            .0
            .join("sessions")
            .join(format!("{}.jsonl", self.session_id))
    }
}

pub(crate) async fn setup<A: Adapter + 'static>(
    db: &SqlitePool,
    adapter: A,
    tool_calling: bool,
) -> Result<TestEnv<A>, Box<dyn Error>> {
    let data_dir = TempDir::new()?;
    let sessions = SessionService::new(db.clone(), &data_dir.0);
    let session_id = sessions.create(None).await?.id;
    let providers = Arc::new(ProviderService::new(
        db.clone(),
        "test-secret-key",
        SharedConnector(Arc::new(adapter)),
    ));
    let provider_id = providers
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiCompatible,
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
                context_window: None,
                vendor: String::new(),
                release_date: String::new(),
                features: ModelFeatures::OpenaiChat(Box::new(OpenaiChatFeatures {
                    tools: tool_calling,
                    stream_include_usage: true,
                    enable_thinking: Some(OpenaiBoolFeature {
                        default_value: Some(true),
                    }),
                    ..Default::default()
                })),
            }],
        })
        .await?
        .id;
    let agent = Agent::new(
        sessions.clone(),
        providers,
        data_dir.0.join("workspaces"),
        None,
    );
    Ok(TestEnv {
        agent,
        sessions,
        session_id,
        provider_id,
        data_dir,
    })
}
