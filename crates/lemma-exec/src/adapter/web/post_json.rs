use std::time::Duration;

use futures::StreamExt;
use serde::Serialize;
use serde_json::Value;
use tokio::time::timeout;

use crate::adapter::http_transport::{self, HttpTransport};
use crate::adapter::redactor::Redactor;
use crate::tool::{CancelToken, ToolError};

const POST_TIMEOUT: Duration = Duration::from_secs(60);

pub(crate) async fn post_json<T: HttpTransport, S: Serialize>(
    transport: &T,
    url: String,
    redactor: &Redactor,
    headers: Vec<(String, String)>,
    body: &S,
    cancel: &CancelToken,
) -> Result<Value, ToolError> {
    let payload = http_transport::serialize_body(body)
        .map_err(|e| ToolError::Execution(redactor.apply_text(&e.to_string())))?;
    let request = timeout(POST_TIMEOUT, async move {
        let mut stream = transport
            .post_stream(url, headers, payload)
            .await
            .map_err(|error| ToolError::Execution(redactor.apply_text(&error.to_string())))?;
        let mut bytes = Vec::new();
        while let Some(chunk) = stream.next().await {
            let chunk = chunk
                .map_err(|error| ToolError::Execution(redactor.apply_text(&error.to_string())))?;
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(|error| {
            ToolError::Execution(redactor.apply_text(&format!("bad web response: {error}")))
        })
    });
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err(ToolError::Execution("aborted".to_owned())),
        res = request => res.map_err(|_| {
            ToolError::Execution("web request timed out after 60 seconds".to_owned())
        })?,
    }
}

#[cfg(test)]
mod tests {
    use lemma_core::ModelError;
    use serde::ser::Error as SerError;
    use serde::{Serialize, Serializer};

    use crate::adapter::http_transport::ReqwestTransport;
    use crate::adapter::redactor::Redactor;
    use crate::tool::{CancelToken, ToolError};

    use super::post_json;

    struct FailingBody;

    impl Serialize for FailingBody {
        fn serialize<S: Serializer>(&self, _serializer: S) -> Result<S::Ok, S::Error> {
            Err(SerError::custom("cannot serialize"))
        }
    }

    #[tokio::test]
    async fn post_json_reports_serialization_error_as_execution_error() -> Result<(), ModelError> {
        let res = post_json(
            &ReqwestTransport::new()?,
            "https://example.com".to_owned(),
            &Redactor::new("https://example.com", ""),
            Vec::new(),
            &FailingBody,
            &CancelToken::new(),
        )
        .await;
        assert!(matches!(
            res,
            Err(ToolError::Execution(msg)) if msg.contains("cannot serialize")
        ));
        Ok(())
    }
}
