use lemma_core::ToolSpec;
use serde_json::Value;

use crate::tool::cancel_token::CancelToken;
use crate::tool::definition::{BoxToolFuture, Tool, ToolOutput, ToolProgress};
use crate::tool::tool_error::ToolError;
use crate::tool::web::WebSearchBackend;

/// Web search that tries each configured backend in order.
#[derive(Debug)]
pub struct WebSearchTool {
    backends: Vec<Box<dyn WebSearchBackend>>,
    cancel: CancelToken,
}

impl WebSearchTool {
    /// Creates a search tool with backends in fallback order.
    ///
    /// # Panics
    ///
    /// Panics when `backends` is empty; the tool is registered only when the
    /// search order has an enabled provider.
    #[must_use]
    pub fn new(backends: Vec<Box<dyn WebSearchBackend>>) -> Self {
        Self::with_cancel(backends, CancelToken::new())
    }

    /// Creates a search tool bound to `cancel` so turn cancellation aborts in-flight requests.
    ///
    /// # Panics
    ///
    /// Panics when `backends` is empty.
    #[must_use]
    pub fn with_cancel(backends: Vec<Box<dyn WebSearchBackend>>, cancel: CancelToken) -> Self {
        assert!(!backends.is_empty(), "web_search requires a backend");
        Self { backends, cancel }
    }

    async fn search_backends(&self, args: Value) -> Result<Value, ToolError> {
        validate_query(&args)?;
        if self.cancel.is_cancelled() {
            return Err(ToolError::Execution("aborted".to_owned()));
        }
        let first = &self.backends[0];
        let mut failures = Vec::new();
        let mut last_error = match first.search(args.clone(), &self.cancel).await {
            Ok(result) => return Ok(result),
            Err(error) if self.cancel.is_cancelled() => return Err(error),
            Err(error) => {
                failures.push(format!("{}: {error}", first.name()));
                error
            }
        };
        for backend in &self.backends[1..] {
            if self.cancel.is_cancelled() {
                return Err(ToolError::Execution("aborted".to_owned()));
            }
            match backend
                .search(backend.fallback_args(&args), &self.cancel)
                .await
            {
                Ok(result) => return Ok(result),
                Err(error) if self.cancel.is_cancelled() => return Err(error),
                Err(error) => {
                    failures.push(format!("{}: {error}", backend.name()));
                    last_error = error;
                }
            }
        }
        let message = format!("all search backends failed: {}", failures.join("; "));
        match last_error {
            ToolError::Validation(_) => Err(ToolError::Validation(message)),
            ToolError::Execution(_) => Err(ToolError::Execution(message)),
        }
    }
}

impl<E> Tool<E> for WebSearchTool {
    fn spec(&self) -> ToolSpec {
        self.backends[0].spec()
    }

    fn execute<'exec>(
        &'exec self,
        args: Value,
        _env: &'exec E,
        _on_update: ToolProgress<'exec>,
    ) -> BoxToolFuture<'exec> {
        Box::pin(async move {
            let result = self.search_backends(args).await?;
            Ok(ToolOutput {
                content: format_search_content(&result),
                details: Some(result),
            })
        })
    }
}

fn validate_query(args: &Value) -> Result<(), ToolError> {
    let query = args.get("query").and_then(Value::as_str);
    if query.is_some_and(|query| !query.trim().is_empty()) {
        Ok(())
    } else {
        Err(ToolError::Validation(
            "query must be a nonempty string".to_owned(),
        ))
    }
}

fn format_search_content(result: &Value) -> String {
    let mut blocks = Vec::new();
    if let Some(note) = result
        .get("note")
        .and_then(Value::as_str)
        .filter(|note| !note.is_empty())
    {
        blocks.push(note.to_owned());
    }
    let items = result
        .get("results")
        .and_then(Value::as_array)
        .map_or_default(Vec::as_slice);
    for item in items {
        let title = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let url = item.get("url").and_then(Value::as_str).unwrap_or_default();
        let snippet = item
            .get("text")
            .or(item.get("snippet"))
            .and_then(Value::as_str)
            .unwrap_or_default();
        let mut lines = Vec::new();
        if !title.is_empty() {
            lines.push(title.to_owned());
        }
        if !url.is_empty() {
            lines.push(url.to_owned());
        }
        if !snippet.is_empty() {
            lines.push(snippet.to_owned());
        }
        if !lines.is_empty() {
            blocks.push(lines.join("\n"));
        }
    }
    blocks.join("\n\n")
}
