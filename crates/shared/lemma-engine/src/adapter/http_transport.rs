use std::fmt::Display;
use std::pin::Pin;
use std::time::Duration;

use futures::{Stream, StreamExt};
use reqwest::{Client, RequestBuilder, Response};
use serde_json::Value;

use crate::model::ModelError;

pub type ByteStream = Pin<Box<dyn Stream<Item = Result<Vec<u8>, ModelError>> + Send>>;

const GET_TIMEOUT: Duration = Duration::from_secs(10);

/// Pluggable HTTP layer for provider calls; clones share one client. Every call fails with
/// [`ModelError`] when the request fails or the status is not 2xx, the error carrying the body;
/// GETs time out after 10 seconds.
pub trait HttpTransport: Clone + Send + Sync + 'static {
    fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Value,
    ) -> impl Future<Output = Result<ByteStream, ModelError>> + Send;

    fn get_json(
        &self,
        url: String,
        headers: Vec<(String, String)>,
    ) -> impl Future<Output = Result<Value, ModelError>> + Send;

    fn get_text(
        &self,
        url: String,
        headers: Vec<(String, String)>,
    ) -> impl Future<Output = Result<String, ModelError>> + Send;
}

#[derive(Debug, Clone, Default)]
pub struct ReqwestTransport {
    client: Client,
}

impl ReqwestTransport {
    pub fn new() -> Self {
        Self::default()
    }
}

impl HttpTransport for ReqwestTransport {
    async fn post_stream(
        &self,
        url: String,
        headers: Vec<(String, String)>,
        body: Value,
    ) -> Result<ByteStream, ModelError> {
        let response = send(self.client.post(url).json(&body), headers).await?;
        Ok(Box::pin(response.bytes_stream().map(|chunk| chunk.map(|b| b.to_vec()).map_err(transport))))
    }

    async fn get_json(&self, url: String, headers: Vec<(String, String)>) -> Result<Value, ModelError> {
        send(self.client.get(url).timeout(GET_TIMEOUT), headers).await?.json().await.map_err(transport)
    }

    async fn get_text(&self, url: String, headers: Vec<(String, String)>) -> Result<String, ModelError> {
        send(self.client.get(url).timeout(GET_TIMEOUT), headers).await?.text().await.map_err(transport)
    }
}

async fn send(request: RequestBuilder, headers: Vec<(String, String)>) -> Result<Response, ModelError> {
    let request = headers.into_iter().fold(request, |request, (name, value)| request.header(name, value));
    let response = request.send().await.map_err(transport)?;
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.map_err(transport)?;
        return Err(ModelError::new(format!("upstream {}: {body}", status.as_u16())));
    }
    Ok(response)
}

fn transport(e: impl Display) -> ModelError {
    ModelError::new(format!("transport: {e}"))
}
