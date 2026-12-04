//! Node-API addon that runs the engine inside the Electron engine process.

use std::path::Path;

use lemma_engine::Engine as EngineCore;
use napi::bindgen_prelude::Buffer;
use napi::{Error, Result};
use napi_derive::napi;

#[napi(object)]
pub struct Header {
    pub name: String,
    pub value: String,
}

#[napi(object)]
pub struct ResponseHead {
    pub body: u32,
    pub status: u32,
    pub headers: Vec<Header>,
}

#[napi]
pub struct Engine {
    engine: EngineCore,
}

#[napi]
pub async fn open(data_dir: String) -> Result<Engine> {
    let engine = EngineCore::open(Path::new(&data_dir)).await.map_err(|e| Error::from_reason(e.to_string()))?;
    Ok(Engine { engine })
}

#[napi]
impl Engine {
    #[napi]
    pub async fn request(
        &self,
        method: String,
        path: String,
        headers: Vec<Header>,
        body: Buffer,
    ) -> Result<ResponseHead> {
        let headers: Vec<_> = headers.into_iter().map(|header| (header.name, header.value)).collect();
        let head = self.engine.request(&method, &path, &headers, body.to_vec()).await;
        let head = head.map_err(|e| Error::from_reason(e.to_string()))?;
        let headers = head.headers.into_iter().map(|(name, value)| Header { name, value }).collect();
        Ok(ResponseHead { body: head.body, status: u32::from(head.status), headers })
    }

    /// Reads the next chunk of a response body; `null` marks its end.
    #[napi]
    pub async fn read(&self, body: u32) -> Result<Option<Buffer>> {
        let chunk = self.engine.read(body).await.map_err(|e| Error::from_reason(e.to_string()))?;
        Ok(chunk.map(Buffer::from))
    }

    #[napi]
    pub fn cancel(&self, body: u32) {
        self.engine.cancel(body);
    }

    #[napi]
    pub async fn close(&self) {
        self.engine.close().await;
    }
}
