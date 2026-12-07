use std::path::Path;
use std::sync::Arc;

use lemma_adapter::{HttpConnector, ReqwestTransport};
use lemma_agent::Agent;
use lemma_provider::ProviderService;
use lemma_session::SessionService;
use sqlx::SqlitePool;

use crate::agent_rpc::AgentRpc;
use crate::provider_rpc::ProviderRpc;
use crate::session_rpc::SessionRpc;

type HostConnector = HttpConnector<ReqwestTransport>;

/// The Connect services wired over one database and data directory.
pub(crate) struct AppState {
    pub(crate) providers: ProviderRpc<HostConnector>,
    pub(crate) sessions: SessionRpc<HostConnector>,
    pub(crate) agent: AgentRpc<HostConnector>,
}

impl AppState {
    #[must_use]
    pub(crate) fn new(db: SqlitePool, secret_key: &str, data_dir: &Path) -> Self {
        let transport = ReqwestTransport::new();
        let connector = HttpConnector::new(transport.clone());
        let provider_service = Arc::new(ProviderService::new(db.clone(), secret_key, connector));
        let session_service = SessionService::new(db, data_dir);
        let agent = Arc::new(Agent::new(
            session_service.clone(),
            Arc::clone(&provider_service),
            data_dir.join("workspaces"),
            Some(transport),
        ));
        Self {
            providers: ProviderRpc::new(provider_service),
            sessions: SessionRpc::new(session_service, Arc::clone(&agent)),
            agent: AgentRpc::new(agent),
        }
    }
}
