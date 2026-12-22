use std::io;
use std::path::PathBuf;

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
    /// The data directory could not be created, or its `lemma.lock` could not be
    /// opened or locked for a reason other than another instance holding it.
    #[error("{operation} {}: {source}", .path.display())]
    Lock {
        /// The operation that failed: `create`, `open`, or `lock`.
        operation: &'static str,
        /// The data directory or lock file the operation failed on.
        path: PathBuf,
        /// The file system error.
        source: io::Error,
    },
    /// An existing `secrets.json` could not be read, or a new one could not be created.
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
