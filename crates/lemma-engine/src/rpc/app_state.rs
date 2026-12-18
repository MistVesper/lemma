use std::path::Path;
use std::sync::Arc;

use lemma_exec::adapter::{HttpConnector, ReqwestTransport};
use lemma_store::db::DbPool;
use lemma_store::provider::ProviderService;
use lemma_store::session::SessionService;

use crate::agent::Agent;
use crate::rpc::agent_rpc::AgentRpc;
use crate::rpc::provider_rpc::ProviderRpc;
use crate::rpc::session_rpc::SessionRpc;

type HostConnector = HttpConnector<ReqwestTransport>;

pub(crate) struct AppState {
    pub(crate) provider_service: Arc<ProviderService<HostConnector>>,
    pub(crate) session_service: SessionService,
    pub(crate) agent_service: Arc<Agent<HostConnector>>,
    pub(crate) providers: ProviderRpc<HostConnector>,
    pub(crate) sessions: SessionRpc<HostConnector>,
    pub(crate) agent: AgentRpc<HostConnector>,
}

impl AppState {
    #[must_use]
    pub(crate) fn new(db: DbPool, secret_key: &str, data_dir: &Path) -> Self {
        let transport = ReqwestTransport::new();
        let connector = HttpConnector::new(transport.clone());
        let provider_service = Arc::new(ProviderService::new(db.clone(), secret_key, connector));
        let session_service = SessionService::new(db, data_dir);
        let agent_service = Arc::new(Agent::new(
            session_service.clone(),
            Arc::clone(&provider_service),
            data_dir.join("workspaces"),
            Some(transport),
        ));
        Self {
            providers: ProviderRpc::new(Arc::clone(&provider_service)),
            sessions: SessionRpc::new(Arc::clone(&agent_service)),
            agent: AgentRpc::new(Arc::clone(&agent_service)),
            provider_service,
            session_service,
            agent_service,
        }
    }
}
