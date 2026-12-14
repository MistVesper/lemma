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
    /// `lemma.db` could not be opened or created.
    #[error("open lemma.db: {0}")]
    Database(String),
    /// A migration of `lemma.db` failed.
    #[error("migrate lemma.db: {0}")]
    Migration(String),
    /// Seeding built-in predefined and web providers failed.
    #[error("seed providers: {0}")]
    ProviderSeed(ProviderError),
    /// Synchronizing `session_index` from `sessions/*.jsonl` failed.
    #[error("sync session index: {0}")]
    SessionIndex(SessionError),
    /// Binding the loopback TCP listener failed.
    #[error("bind loopback listener: {0}")]
    Bind(String),
}
