use std::time::Duration;

use futures::StreamExt;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::time;

use crate::adapter::http_transport::HttpTransport;
use crate::model::ModelError;
use crate::tool::ToolError;

const POST_TIMEOUT: Duration = Duration::from_secs(60);

/// A keyed JSON API at one base URL.
#[derive(Debug, Clone)]
pub(crate) struct WebApi<T> {
    base_url: String,
    key_header: (String, String),
    transport: T,
}

impl<T: HttpTransport> WebApi<T> {
    pub(crate) fn new(mut base_url: String, key_header: (String, String), transport: T) -> Self {
        base_url.truncate(base_url.trim_end_matches('/').len());
        Self { base_url, key_header, transport }
    }

    /// POSTs `body` to `path` and decodes the JSON reply, failing with `bad web response` when the
    /// reply is not JSON and `bad <what> response` when it does not match `R`. The request and the
    /// reply body together get 60 seconds.
    pub(crate) async fn post<R: DeserializeOwned>(&self, path: &str, body: Value, what: &str) -> Result<R, ToolError> {
        let execution = |error: ModelError| ToolError::Execution(error.to_string());
        let url = format!("{}{path}", self.base_url);
        let reply = time::timeout(POST_TIMEOUT, async {
            let mut stream =
                self.transport.post_stream(url, vec![self.key_header.clone()], body).await.map_err(execution)?;
            let mut bytes = Vec::new();
            while let Some(chunk) = stream.next().await {
                bytes.extend(chunk.map_err(execution)?);
            }
            serde_json::from_slice::<Value>(&bytes)
                .map_err(|error| ToolError::Execution(format!("bad web response: {error}")))
        })
        .await
        .map_err(|_| ToolError::Execution("web request timed out after 60 seconds".to_owned()))??;
        serde_json::from_value(reply).map_err(|error| ToolError::Execution(format!("bad {what} response: {error}")))
    }
}
