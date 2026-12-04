use std::pin::Pin;

use serde_json::Value;
use thiserror::Error;

use crate::model::ToolSpec;
use crate::tool::{LocalExecEnv, WebFetchTool, WebSearchTool, builtin, web};

pub type BoxToolFuture<'exec> = Pin<Box<dyn Future<Output = Result<Value, ToolError>> + Send + 'exec>>;

/// The prefix tells the model whether to fix its arguments or the situation.
#[derive(Debug, Error)]
pub enum ToolError {
    #[error("validation error: {0}")]
    Validation(String),
    #[error("execution error: {0}")]
    Execution(String),
}

#[derive(Debug)]
pub enum Tool {
    ReadFile,
    WriteFile,
    Bash,
    WebSearch(WebSearchTool),
    WebFetch(WebFetchTool),
}

impl Tool {
    /// The name the model calls the tool by.
    pub fn name(&self) -> &'static str {
        match self {
            Self::ReadFile => "read_file",
            Self::WriteFile => "write_file",
            Self::Bash => "bash",
            Self::WebSearch(_) => "web_search",
            Self::WebFetch(_) => "web_fetch",
        }
    }

    pub fn spec(&self) -> ToolSpec {
        let (description, parameters) = match self {
            Self::ReadFile => builtin::read_file_spec(),
            Self::WriteFile => builtin::write_file_spec(),
            Self::Bash => builtin::bash_spec(),
            Self::WebSearch(tool) => return tool.spec(),
            Self::WebFetch(_) => web::fetch_spec(),
        };
        ToolSpec { name: self.name().to_owned(), description: description.to_owned(), parameters }
    }

    pub async fn execute(&self, args: Value, env: &LocalExecEnv) -> Result<Value, ToolError> {
        match self {
            Self::ReadFile => builtin::read_file(args, env).await,
            Self::WriteFile => builtin::write_file(args, env).await,
            Self::Bash => builtin::bash(args, env).await,
            Self::WebSearch(tool) => tool.execute(args).await,
            Self::WebFetch(tool) => tool.execute(args).await,
        }
    }
}
