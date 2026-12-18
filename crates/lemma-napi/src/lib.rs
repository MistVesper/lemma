//! Node-API addon that runs the engine over a loopback HTTP server inside
//! the Electron utility process.

use std::path::Path;

use lemma_engine::LoopbackServer;
use lemma_engine::logging::{Console, install};
use napi::{Error, Result};
use napi_derive::napi;

/// Loopback endpoint details of a started [`Engine`].
#[napi(object)]
#[derive(Debug, Clone)]
pub struct EngineEndpoint {
    /// Loopback TCP port bound on `127.0.0.1`.
    pub port: u32,
    /// Per-launch 256-bit hex bearer token required on every request.
    pub token: String,
}

/// The running loopback engine server.
#[napi]
#[derive(Debug)]
pub struct Engine {
    server: LoopbackServer,
}

/// Starts the engine and its loopback HTTP server over `data_dir`, logging
/// engine diagnostics to standard error and to `<data_dir>/logs`.
///
/// # Errors
///
/// The startup step that failed, from [`LoopbackServer::start`].
#[napi]
pub async fn start(data_dir: String) -> Result<Engine> {
    install(Console::Stderr);
    LoopbackServer::start(Path::new(&data_dir))
        .await
        .map(|server| Engine { server })
        .map_err(|e| {
            tracing::error!(error = %e, "engine startup failed");
            Error::from_reason(e.to_string())
        })
}

#[napi]
impl Engine {
    /// Loopback port and bearer token for connecting to this engine.
    #[napi]
    #[must_use]
    pub fn endpoint(&self) -> EngineEndpoint {
        EngineEndpoint {
            port: u32::from(self.server.port()),
            token: self.server.token().to_owned(),
        }
    }

    /// Signals active runs and open streams to stop immediately.
    #[napi]
    pub fn shutdown(&self) {
        self.server.shutdown();
    }

    /// Stops the loopback listener, closes the database, and releases `lemma.lock`.
    #[napi]
    pub async fn close(&self) {
        self.server.close().await;
    }
}
