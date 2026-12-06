use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use uuid::Uuid;

use lemma_agent::{Agent, BranchTarget, TurnRequest};
use lemma_model::{
    Adapter, ApiFormat, BoxEventStream, Connector, Endpoint, ModelError, ModelRequest,
};
use lemma_provider::{CreateCustomInput, ProviderModel, ProviderService};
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

pub(crate) struct TestEnv<A> {
    pub(crate) agent: Agent<SharedConnector<A>>,
    pub(crate) sessions: SessionService,
    pub(crate) session_id: Uuid,
    provider_id: Uuid,
    _workspaces: TempDir,
}

impl<A> TestEnv<A> {
    pub(crate) fn request(&self) -> TurnRequest {
        TurnRequest {
            session_id: self.session_id,
            provider_id: self.provider_id,
            model: "m".to_owned(),
            content: "hello".to_owned(),
            branch: BranchTarget::ActiveLeaf,
        }
    }
}

pub(crate) async fn setup<A: Adapter + 'static>(
    db: &SqlitePool,
    adapter: A,
    tool_calling: bool,
) -> Result<TestEnv<A>, Box<dyn Error>> {
    let workspaces = TempDir::new()?;
    let sessions = SessionService::new(db.clone());
    let session_id = sessions.create(None).await?.id;
    let providers = Arc::new(ProviderService::new(
        db.clone(),
        "test-secret-key",
        SharedConnector(Arc::new(adapter)),
    ));
    let provider_id = providers
        .create_custom(CreateCustomInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: format!("p-{}", Uuid::new_v4()),
            name: "Test".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: vec![ProviderModel {
                id: "m".to_owned(),
                tool_calling,
            }],
        })
        .await?
        .id;
    let agent = Agent::new(sessions.clone(), providers, workspaces.0.clone(), None);
    Ok(TestEnv {
        agent,
        sessions,
        session_id,
        provider_id,
        _workspaces: workspaces,
    })
}
