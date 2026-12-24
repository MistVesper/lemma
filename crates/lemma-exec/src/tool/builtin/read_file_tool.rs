use std::path::Path;

use lemma_core::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tool::definition::{BoxToolFuture, Tool, ToolOutput, ToolProgress};
use crate::tool::exec_env::ExecEnv;
use crate::tool::tool_error::ToolError;

#[derive(Deserialize)]
struct ReadFileArgs {
    path: String,
}

/// Tool for reading a file in a session directory.
#[derive(Debug)]
pub struct ReadFileTool;

impl<E: ExecEnv> Tool<E> for ReadFileTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "read_file".to_string(),
            description: "Reads the complete contents of a file at the specified path.".to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Absolute file path inside one of the session directories. A relative path is accepted when the session has one directory."
                    }
                },
                "required": ["path"]
            }),
        }
    }

    fn execute<'exec>(
        &'exec self,
        args: Value,
        env: &'exec E,
        _on_update: ToolProgress<'exec>,
    ) -> BoxToolFuture<'exec> {
        Box::pin(async move {
            let parsed: ReadFileArgs =
                serde_json::from_value(args).map_err(|e| ToolError::Validation(e.to_string()))?;
            let content = env.read_file(Path::new(&parsed.path)).await?;
            Ok(ToolOutput {
                content,
                details: Some(json!({ "path": parsed.path })),
            })
        })
    }
}
