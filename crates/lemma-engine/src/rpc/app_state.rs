use std::path::Path;
use std::sync::Arc;

use lemma_exec::adapter::{HttpConnector, ReqwestTransport};
use lemma_store::provider::ProviderService;
use lemma_store::session::SessionService;

use crate::agent::Agent;
use crate::engine_open_error::EngineOpenError;
use crate::rpc::agent_rpc::AgentRpc;
use crate::rpc::provider_rpc::ProviderRpc;
use crate::rpc::session_rpc::SessionRpc;

type HostConnector = HttpConnector<ReqwestTransport>;

pub(crate) struct AppState {
    pub(crate) agent_service: Arc<Agent<HostConnector>>,
    pub(crate) providers: ProviderRpc<HostConnector>,
    pub(crate) sessions: SessionRpc<HostConnector>,
    pub(crate) agent: AgentRpc<HostConnector>,
}

impl AppState {
    /// Opens the provider and session stores under `data_dir` and seeds the built-in providers.
    pub(crate) async fn open(secret_key: &str, data_dir: &Path) -> Result<Self, EngineOpenError> {
        let transport = ReqwestTransport::new();
        let connector = HttpConnector::new(transport.clone());
        let provider_service = ProviderService::open(data_dir, secret_key, connector)
            .map_err(EngineOpenError::Providers)?;
        provider_service
            .seed_defaults()
            .await
            .map_err(EngineOpenError::Providers)?;
        let session_service = SessionService::open(data_dir)
            .await
            .map_err(EngineOpenError::Sessions)?;
        let provider_service = Arc::new(provider_service);
        let agent_service = Arc::new(Agent::new(
            session_service,
            Arc::clone(&provider_service),
            Some(transport),
        ));
        Ok(Self {
            providers: ProviderRpc::new(provider_service),
            sessions: SessionRpc::new(Arc::clone(&agent_service)),
            agent: AgentRpc::new(Arc::clone(&agent_service)),
            agent_service,
        })
    }
}
