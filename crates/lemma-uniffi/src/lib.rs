//! UniFFI facade for Android: starts the engine and its loopback HTTP server
//! over a data directory.

mod platform_verifier;

use std::path::Path;

use lemma_engine::LoopbackServer;
use lemma_engine::logging::{Console, install};
use thiserror::Error;

uniffi::setup_scaffolding!();

/// Failures of the engine facade.
#[derive(Debug, Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum EngineError {
    /// A startup step of [`LemmaEngine::open`] failed.
    #[error("{0}")]
    Open(String),
}

/// Loopback endpoint details of an open [`LemmaEngine`].
#[derive(Debug, Clone, uniffi::Record)]
pub struct EngineEndpoint {
    /// Loopback TCP port bound on `127.0.0.1`.
    pub port: u16,
    /// Per-launch 256-bit hex bearer token required on every request.
    pub token: String,
}

/// The running loopback engine server.
#[derive(Debug, uniffi::Object)]
pub struct LemmaEngine {
    server: LoopbackServer,
}

#[uniffi::export(async_runtime = "tokio")]
impl LemmaEngine {
    /// Opens the engine over `data_dir` and binds its loopback HTTP server.
    ///
    /// # Errors
    ///
    /// [`EngineError::Open`] naming the startup step that failed.
    #[uniffi::constructor]
    pub async fn open(data_dir: String) -> Result<Self, EngineError> {
        install_console();
        LoopbackServer::start(Path::new(&data_dir))
            .await
            .map(|server| Self { server })
            .map_err(|e| {
                tracing::error!(error = %e, "engine startup failed");
                EngineError::Open(e.to_string())
            })
    }

    /// Loopback port and bearer token for connecting to this engine.
    #[must_use]
    pub fn endpoint(&self) -> EngineEndpoint {
        EngineEndpoint {
            port: self.server.port(),
            token: self.server.token().to_owned(),
        }
    }

    /// Signals active runs and open streams to stop immediately.
    pub fn abort(&self) {
        self.server.shutdown();
    }

    /// Stops the loopback listener, closes the database, and releases `lemma.lock`.
    pub async fn shutdown(&self) {
        self.server.close().await;
    }
}

#[cfg(target_os = "android")]
fn install_console() {
    install(Console::Logcat);
}

#[cfg(not(target_os = "android"))]
fn install_console() {
    install(Console::Stderr);
}
