use lemma_core::ToolSpec;
use serde_json::{Value, json};

use crate::tool::cancel_token::CancelToken;
use crate::tool::definition::{BoxToolFuture, Tool, ToolOutput, ToolProgress};
use crate::tool::tool_error::ToolError;
use crate::tool::web::WebFetchBackend;

/// Web page fetching that tries each configured backend in order.
#[derive(Debug)]
pub struct WebFetchTool {
    backends: Vec<Box<dyn WebFetchBackend>>,
    cancel: CancelToken,
}

impl WebFetchTool {
    /// Creates a fetch tool with backends in fallback order.
    ///
    /// # Panics
    ///
    /// Panics when `backends` is empty; the tool is registered only when the
    /// fetch order has an enabled provider.
    #[must_use]
    pub fn new(backends: Vec<Box<dyn WebFetchBackend>>) -> Self {
        Self::with_cancel(backends, CancelToken::new())
    }

    /// Creates a fetch tool bound to `cancel` so turn cancellation aborts in-flight requests.
    ///
    /// # Panics
    ///
    /// Panics when `backends` is empty.
    #[must_use]
    pub fn with_cancel(backends: Vec<Box<dyn WebFetchBackend>>, cancel: CancelToken) -> Self {
        assert!(!backends.is_empty(), "web_fetch requires a backend");
        Self { backends, cancel }
    }

    async fn fetch_backends(&self, url: &str) -> Result<Value, ToolError> {
        let mut failures = Vec::new();
        let mut last_error = None;
        for backend in &self.backends {
            if self.cancel.is_cancelled() {
                return Err(ToolError::Execution("aborted".to_owned()));
            }
            match backend.fetch(url.to_owned(), &self.cancel).await {
                Ok(result) => return Ok(result),
                Err(error) if self.cancel.is_cancelled() => return Err(error),
                Err(error) => {
                    failures.push(format!("{}: {error}", backend.name()));
                    last_error = Some(error);
                }
            }
        }
        let message = format!("all fetch backends failed: {}", failures.join("; "));
        match last_error {
            Some(ToolError::Validation(_)) => Err(ToolError::Validation(message)),
            _ => Err(ToolError::Execution(message)),
        }
    }
}

impl<E> Tool<E> for WebFetchTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "web_fetch".to_owned(),
            description: "Fetches a web page and returns its title and textual content.".to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "url": {
                        "type": "string",
                        "description": "The nonempty absolute URL of the page to fetch."
                    }
                },
                "required": ["url"]
            }),
        }
    }

    fn execute<'exec>(
        &'exec self,
        args: Value,
        _env: &'exec E,
        _on_update: ToolProgress<'exec>,
    ) -> BoxToolFuture<'exec> {
        Box::pin(async move {
            let url = args
                .get("url")
                .and_then(Value::as_str)
                .filter(|url| !url.trim().is_empty())
                .ok_or_else(|| ToolError::Validation("url must be a nonempty string".to_owned()))?;
            let result = self.fetch_backends(url).await?;
            Ok(ToolOutput {
                content: format_fetch_content(&result),
                details: Some(result),
            })
        })
    }
}

fn format_fetch_content(result: &Value) -> String {
    let title = result
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .trim();
    let content = result
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if title.is_empty() {
        content.to_owned()
    } else {
        format!("{title}\n\n{content}")
    }
}
