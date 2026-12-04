use std::path::PathBuf;
use std::sync::Arc;

use crate::adapter::{HttpConnector, ReqwestTransport};
use crate::agent::Agent;
use crate::provider::ProviderService;
use crate::session::SessionService;
use sqlx::SqlitePool;

use crate::rpc::agent_rpc::AgentRpc;
use crate::rpc::provider_rpc::ProviderRpc;
use crate::rpc::session_rpc::SessionRpc;

type HostConnector = HttpConnector<ReqwestTransport>;

/// The Connect services wired over one database.
#[derive(Debug)]
pub(crate) struct AppState {
    pub(crate) providers: ProviderRpc<HostConnector>,
    pub(crate) sessions: SessionRpc,
    pub(crate) agent: AgentRpc<HostConnector>,
}

impl AppState {
    #[must_use]
    pub(crate) fn new(db: SqlitePool, secret_key: &str, workspaces_dir: PathBuf) -> Self {
        let transport = ReqwestTransport::new();
        let connector = HttpConnector::new(transport.clone());
        let provider_service = Arc::new(ProviderService::new(db.clone(), secret_key, connector));
        let session_service = SessionService::new(db);
        let agent = Arc::new(Agent::new(
            session_service.clone(),
            Arc::clone(&provider_service),
            workspaces_dir,
            Some(transport),
        ));
        Self {
            providers: ProviderRpc { domain: provider_service },
            sessions: SessionRpc { domain: session_service, active_turns: agent.active_turns() },
            agent: AgentRpc::new(agent),
        }
    }
}
