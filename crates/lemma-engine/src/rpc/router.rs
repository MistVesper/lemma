use std::path::Path;
use std::sync::Arc;

use axum::Router;
use lemma_exec::adapter::{HttpConnector, ReqwestTransport};
use lemma_store::db::DbPool;

use crate::agent::Agent;
use crate::engine_open_error::EngineOpenError;
use crate::rpc::app_state::AppState;

pub(crate) struct BuiltRouter {
    pub(crate) router: Router,
    pub(crate) agent: Arc<Agent<HttpConnector<ReqwestTransport>, ReqwestTransport>>,
}

pub(crate) async fn build_router(
    db: DbPool,
    secret_key: &str,
    data_dir: &Path,
) -> Result<BuiltRouter, EngineOpenError> {
    let state = AppState::new(db, secret_key, data_dir);
    state
        .provider_service
        .seed_defaults()
        .await
        .map_err(EngineOpenError::ProviderSeed)?;
    state
        .session_service
        .sync_index()
        .await
        .map_err(EngineOpenError::SessionIndex)?;
    let agent_handle = Arc::clone(&state.agent_service);
    let agent = connectrpc::Router::new()
        .add_service(Arc::new(state.agent))
        .into_axum_service();
    let sessions = connectrpc::Router::new()
        .add_service(Arc::new(state.sessions))
        .into_axum_service();
    let providers = connectrpc::Router::new()
        .add_service(Arc::new(state.providers))
        .into_axum_service();
    let router = Router::new()
        .route_service("/lemma.v1.AgentService/{*path}", agent)
        .route_service("/lemma.v1.SessionService/{*path}", sessions)
        .route_service("/lemma.v1.ProviderService/{*path}", providers);
    Ok(BuiltRouter {
        router,
        agent: agent_handle,
    })
}
