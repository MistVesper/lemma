use lemma_fs::DataDirLockError;
use lemma_http::TransportError;
use lemma_provider::ProviderError;
use lemma_session::SessionError;
use lemma_workspace::{EnvironmentError, WorkspaceError};
use thiserror::Error;

/// Failures of [`Engine::open`](crate::Engine::open), by startup step.
#[derive(Debug, Error)]
pub enum EngineOpenError {
    /// The data directory could not be created or locked, for example because another engine
    /// instance holds it.
    #[error("{0}")]
    DataDirLock(DataDirLockError),
    /// The HTTP client for provider calls could not be built.
    #[error("{0}")]
    HttpClient(TransportError),
    /// `providers.json` or `auth.db` could not be read, parsed, or seeded with the built-in
    /// providers.
    #[error("open providers: {0}")]
    Providers(ProviderError),
    /// `environment.json` could not be read or parsed.
    #[error("open environment: {0}")]
    Environment(EnvironmentError),
    /// The data directory could not be resolved.
    #[error("open workspaces: {0}")]
    Workspaces(WorkspaceError),
    /// `drafts.json` could not be read or parsed, or `sessions/` could not be listed.
    #[error("open sessions: {0}")]
    Sessions(SessionError),
}
