use std::path::Path;

use lemma_core::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tool::definition::{BoxToolFuture, Tool, ToolOutput, ToolProgress};
use crate::tool::exec_env::ExecEnv;
use crate::tool::tool_error::ToolError;

#[derive(Deserialize)]
struct WriteFileArgs {
    path: String,
    content: String,
}

/// Tool for creating or overwriting a file in a session directory.
#[derive(Debug)]
pub struct WriteFileTool;

impl<E: ExecEnv> Tool<E> for WriteFileTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "write_file".to_string(),
            description: "Creates or overwrites a file at the specified path with content."
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Absolute file path inside one of the session directories. A relative path is accepted when the session has one directory."
                    },
                    "content": {
                        "type": "string",
                        "description": "Text content to write."
                    }
                },
                "required": ["path", "content"]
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
            let parsed: WriteFileArgs =
                serde_json::from_value(args).map_err(|e| ToolError::Validation(e.to_string()))?;
            env.write_file(Path::new(&parsed.path), &parsed.content)
                .await?;
            let bytes = parsed.content.len();
            Ok(ToolOutput {
                content: format!("wrote {bytes} bytes to {}", parsed.path),
                details: Some(json!({ "path": parsed.path, "bytes": bytes })),
            })
        })
    }
}
