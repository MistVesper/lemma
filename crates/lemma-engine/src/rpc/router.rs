use std::sync::Arc;

use axum::Router;
use lemma_core::Connector;
use lemma_store::provider::ProviderService;

use crate::agent::Agent;
use crate::rpc::app_state::AppState;

pub(crate) fn build_router<C: Connector>(
    providers: Arc<ProviderService<C>>,
    agent: &Arc<Agent<C>>,
) -> Router {
    let state = AppState::new(providers, agent);
    let agent = connectrpc::Router::new()
        .add_service(Arc::new(state.agent))
        .into_axum_service();
    let sessions = connectrpc::Router::new()
        .add_service(Arc::new(state.sessions))
        .into_axum_service();
    let providers = connectrpc::Router::new()
        .add_service(Arc::new(state.providers))
        .into_axum_service();
    Router::new()
        .route_service("/lemma.v1.AgentService/{*path}", agent)
        .route_service("/lemma.v1.SessionService/{*path}", sessions)
        .route_service("/lemma.v1.ProviderService/{*path}", providers)
}
