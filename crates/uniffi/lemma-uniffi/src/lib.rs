//! UniFFI facade that runs the engine for Android.

mod platform_verifier;

use std::path::Path;

use lemma_engine::Engine;
use thiserror::Error;

uniffi::setup_scaffolding!();

#[derive(Debug, Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum EngineError {
    #[error("{0}")]
    Open(String),
    /// A request was malformed, or its response body is not open or failed while streaming.
    #[error("{0}")]
    Transport(String),
}

#[derive(uniffi::Record)]
pub struct Header {
    pub name: String,
    pub value: String,
}

#[derive(uniffi::Record)]
pub struct ResponseHead {
    pub body: u32,
    pub status: u16,
    pub headers: Vec<Header>,
}

#[derive(uniffi::Object)]
pub struct LemmaEngine {
    engine: Engine,
}

#[uniffi::export(async_runtime = "tokio")]
impl LemmaEngine {
    #[uniffi::constructor]
    pub async fn open(data_dir: String) -> Result<Self, EngineError> {
        let engine = Engine::open(Path::new(&data_dir)).await.map_err(|e| EngineError::Open(e.to_string()))?;
        Ok(Self { engine })
    }

    pub async fn request(
        &self,
        method: String,
        path: String,
        headers: Vec<Header>,
        body: Vec<u8>,
    ) -> Result<ResponseHead, EngineError> {
        let headers: Vec<_> = headers.into_iter().map(|header| (header.name, header.value)).collect();
        let head = self.engine.request(&method, &path, &headers, body).await;
        let head = head.map_err(|e| EngineError::Transport(e.to_string()))?;
        let headers = head.headers.into_iter().map(|(name, value)| Header { name, value }).collect();
        Ok(ResponseHead { body: head.body, status: head.status, headers })
    }

    /// Reads the next chunk of a response body; `None` marks its end.
    pub async fn read(&self, body: u32) -> Result<Option<Vec<u8>>, EngineError> {
        self.engine.read(body).await.map_err(|e| EngineError::Transport(e.to_string()))
    }

    pub fn cancel(&self, body: u32) {
        self.engine.cancel(body);
    }

    /// Closes the engine's database: later requests fail, and a second call does nothing.
    pub async fn shutdown(&self) {
        self.engine.close().await;
    }
}
