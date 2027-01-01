use std::path::Path;
use std::sync::Arc;

use lemma_engine::logging::{Console, install};
use lemma_engine::{CatalogRefresh, ClientConnection};
use napi::threadsafe_function::{ThreadsafeFunction, ThreadsafeFunctionCallMode};
use napi::{Error, Result, Status};
use napi_derive::napi;
use tokio::runtime::Handle;

use crate::connection::Connection;

/// JavaScript callback taking a line for the client, or `null` once its
/// connection has ended.
type FrameCallback = ThreadsafeFunction<Option<String>, (), Option<String>, Status, false>;

/// A running engine.
#[napi]
#[derive(Debug)]
pub struct Engine {
    engine: lemma_engine::Engine,
    runtime: Handle,
}

/// Opens the engine over `data_dir`, logging engine diagnostics to standard
/// error and to `<data_dir>/logs`.
///
/// # Errors
///
/// The startup step that failed, from [`lemma_engine::Engine::open`].
#[napi]
pub async fn start(data_dir: String) -> Result<Engine> {
    install(Console::Stderr);
    lemma_engine::Engine::open(Path::new(&data_dir), CatalogRefresh::Background)
        .await
        .map(|engine| Engine {
            engine,
            runtime: Handle::current(),
        })
        .map_err(|e| {
            tracing::error!(error = %e, "engine startup failed");
            Error::from_reason(e.to_string())
        })
}

#[napi]
impl Engine {
    /// Connects a client: `on_frame` receives every line for it in order, then
    /// `null` once the connection has ended on either side.
    #[napi]
    #[must_use]
    pub fn connect(&self, on_frame: FrameCallback) -> Connection {
        let _guard = self.runtime.enter();
        let client = Arc::new(ClientConnection::open(self.engine.clone()));
        let outgoing = Arc::clone(&client);
        self.runtime.spawn(async move {
            while let Some(line) = outgoing.next().await {
                on_frame.call(Some(line), ThreadsafeFunctionCallMode::NonBlocking);
            }
            on_frame.call(None, ThreadsafeFunctionCallMode::NonBlocking);
        });
        Connection::new(client)
    }

    /// Aborts active runs and ends every connection.
    #[napi]
    pub fn shutdown(&self) {
        self.engine.shutdown();
    }

    /// Waits up to 3 seconds for calls and runs to finish, and releases `lemma.lock` once they
    /// have.
    #[napi]
    pub async fn close(&self) {
        self.engine.close().await;
    }
}
