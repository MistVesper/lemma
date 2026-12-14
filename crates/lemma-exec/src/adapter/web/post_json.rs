use std::time::Duration;

use futures::StreamExt;
use serde::Serialize;
use serde_json::Value;
use tokio::time::timeout;

use crate::adapter::http_transport::{self, HttpTransport};
use crate::tool::{CancelToken, ToolError};

const POST_TIMEOUT: Duration = Duration::from_secs(60);

pub(crate) async fn post_json<T: HttpTransport, S: Serialize>(
    transport: &T,
    url: String,
    headers: Vec<(String, String)>,
    body: &S,
    cancel: &CancelToken,
) -> Result<Value, ToolError> {
    let payload =
        http_transport::serialize_body(body).map_err(|e| ToolError::Execution(e.to_string()))?;
    let request = timeout(POST_TIMEOUT, async move {
        let mut stream = transport
            .post_stream(url, headers, payload)
            .await
            .map_err(|error| ToolError::Execution(error.to_string()))?;
        let mut bytes = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|error| ToolError::Execution(error.to_string()))?;
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes)
            .map_err(|error| ToolError::Execution(format!("bad web response: {error}")))
    });
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(ToolError::Execution("aborted".to_owned())),
        res = request => res.map_err(|_| {
            ToolError::Execution("web request timed out after 60 seconds".to_owned())
        })?,
    }
}
