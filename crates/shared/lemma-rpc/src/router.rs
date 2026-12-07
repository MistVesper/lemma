use std::path::Path;
use std::sync::Arc;

use axum::Router;
use sqlx::SqlitePool;

use crate::app_state::AppState;

/// Builds the Connect router serving `AgentService`, `SessionService`, and
/// `ProviderService` over `db` and `data_dir`. Provider API keys are sealed
/// under a key derived from `secret_key`; sessions live under
/// `<data_dir>/sessions/` and turns run tools in the session's bound directory
/// or `<data_dir>/workspaces/<session_id>`.
pub fn router(db: SqlitePool, secret_key: &str, data_dir: &Path) -> Router {
    let state = AppState::new(db, secret_key, data_dir);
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
