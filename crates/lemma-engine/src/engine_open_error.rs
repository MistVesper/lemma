use lemma_store::provider::ProviderError;
use lemma_store::session::SessionError;
use serde_json::Error as JsonError;
use thiserror::Error;

/// Failures of [`Engine::open`](crate::Engine::open), by startup step.
#[derive(Debug, Error)]
pub enum EngineOpenError {
    /// Another engine instance already holds `<data_dir>/lemma.lock`.
    #[error("data directory is locked by another running instance: {0}")]
    DataDirLocked(String),
    /// An existing `secrets.json` could not be read, or the data directory or
    /// a new `secrets.json` could not be created.
    #[error("{0}")]
    Secrets(String),
    /// `secrets.json` could not be parsed.
    #[error("secrets.json: {0}")]
    SecretsJson(JsonError),
    /// `providers.json` could not be read, parsed, or seeded with the built-in providers.
    #[error("open providers: {0}")]
    Providers(ProviderError),
    /// `drafts.json` could not be read or parsed, or `sessions/` could not be listed.
    #[error("open sessions: {0}")]
    Sessions(SessionError),
    /// Binding the loopback TCP listener failed.
    #[error("bind loopback listener: {0}")]
    Bind(String),
}
