use std::path::PathBuf;
use std::sync::Arc;

use axum::Router;
use sqlx::SqlitePool;

use crate::adapter::{HttpConnector, ReqwestTransport};
use crate::agent::Agent;
use crate::provider::ProviderService;
use crate::rpc::agent_rpc::AgentRpc;
use crate::rpc::provider_rpc::ProviderRpc;
use crate::rpc::session_rpc::SessionRpc;
use crate::session::SessionService;

/// Serves `AgentService`, `SessionService`, and `ProviderService` over `db`. Provider API keys are sealed under a key
/// derived from `secret_key`; turns run tools in the session's directory, or else in its workspace under
/// `workspaces_dir`.
pub(crate) fn router(db: SqlitePool, secret_key: &str, workspaces_dir: PathBuf) -> Router {
    let transport = ReqwestTransport::new();
    let providers = Arc::new(ProviderService::new(db.clone(), secret_key, HttpConnector::new(transport.clone())));
    let sessions = SessionService::new(db);
    let agent = Arc::new(Agent::new(sessions.clone(), Arc::clone(&providers), workspaces_dir, transport));
    let running = Arc::clone(&agent.running);
    let service = connectrpc::Router::new()
        .add_service(Arc::new(AgentRpc { agent }))
        .add_service(Arc::new(SessionRpc { domain: sessions, running }))
        .add_service(Arc::new(ProviderRpc { domain: providers }))
        .into_axum_service();
    Router::new()
        .route_service("/lemma.v1.AgentService/{*path}", service.clone())
        .route_service("/lemma.v1.SessionService/{*path}", service.clone())
        .route_service("/lemma.v1.ProviderService/{*path}", service)
}
