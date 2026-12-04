use std::fmt::Debug;

use serde_json::{Value, json};

use crate::model::ToolSpec;
use crate::tool::{BoxToolFuture, ToolError};

pub trait WebSearchBackend: Debug + Send + Sync {
    /// Names the backend in the failure the model sees when every backend fails.
    fn name(&self) -> &'static str;

    fn spec(&self) -> ToolSpec;

    fn search<'exec>(&'exec self, args: Value) -> BoxToolFuture<'exec>;

    /// Translates arguments written for the primary backend's spec.
    fn fallback_args(&self, args: &Value) -> Value;
}

pub trait WebFetchBackend: Debug + Send + Sync {
    fn name(&self) -> &'static str;

    fn fetch<'exec>(&'exec self, url: String) -> BoxToolFuture<'exec>;
}

/// Offers the primary backend's spec and falls back through the others in order.
#[derive(Debug)]
pub struct WebSearchTool(Vec<Box<dyn WebSearchBackend>>);

impl WebSearchTool {
    /// # Panics
    ///
    /// Without a backend.
    pub fn new(backends: Vec<Box<dyn WebSearchBackend>>) -> Self {
        assert!(!backends.is_empty(), "web_search requires a backend");
        Self(backends)
    }

    pub fn spec(&self) -> ToolSpec {
        self.0[0].spec()
    }

    /// When every backend fails, the error lists each failure and takes its kind from the last one.
    pub async fn execute(&self, args: Value) -> Result<Value, ToolError> {
        if !args.get("query").and_then(Value::as_str).is_some_and(|query| !query.trim().is_empty()) {
            return Err(ToolError::Validation("query must be a nonempty string".to_owned()));
        }
        let mut failures = Vec::new();
        let mut last_error = None;
        for (index, backend) in self.0.iter().enumerate() {
            let args = if index == 0 { args.clone() } else { backend.fallback_args(&args) };
            match backend.search(args).await {
                Ok(result) => return Ok(result),
                Err(error) => {
                    failures.push(format!("{}: {error}", backend.name()));
                    last_error = Some(error);
                }
            }
        }
        let message = format!("all search backends failed: {}", failures.join("; "));
        match last_error {
            Some(ToolError::Validation(_)) => Err(ToolError::Validation(message)),
            _ => Err(ToolError::Execution(message)),
        }
    }
}

/// Falls back through the backends in order and returns the last error when all fail.
#[derive(Debug)]
pub struct WebFetchTool(Vec<Box<dyn WebFetchBackend>>);

impl WebFetchTool {
    /// # Panics
    ///
    /// Without a backend.
    pub fn new(backends: Vec<Box<dyn WebFetchBackend>>) -> Self {
        assert!(!backends.is_empty(), "web_fetch requires a backend");
        Self(backends)
    }

    pub async fn execute(&self, args: Value) -> Result<Value, ToolError> {
        let url = args.get("url").and_then(Value::as_str).filter(|url| !url.trim().is_empty());
        let url = url.ok_or_else(|| ToolError::Validation("url must be a nonempty string".to_owned()))?;
        let mut fetched = self.0[0].fetch(url.to_owned()).await;
        for backend in &self.0[1..] {
            if fetched.is_err() {
                fetched = backend.fetch(url.to_owned()).await;
            }
        }
        fetched
    }
}

pub(super) fn fetch_spec() -> (&'static str, Value) {
    let url = json!({ "type": "string", "description": "The nonempty absolute URL of the page to fetch." });
    let parameters = json!({ "type": "object", "properties": { "url": url }, "required": ["url"] });
    ("Fetches a web page and returns its title and textual content.", parameters)
}
