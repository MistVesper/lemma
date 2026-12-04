use std::path::Path;
use std::time::Duration;

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::tool::{LocalExecEnv, ToolError};

const DEFAULT_TIMEOUT_SECS: u64 = 300;
const MAX_TIMEOUT_SECS: u64 = 3600;
const PATH: &str = "File path, relative to the session directory or absolute inside it.";

pub(super) fn read_file_spec() -> (&'static str, Value) {
    let parameters = json!({
        "type": "object",
        "properties": { "path": { "type": "string", "description": PATH } },
        "required": ["path"]
    });
    ("Reads the complete contents of a file at the specified path.", parameters)
}

pub(super) fn write_file_spec() -> (&'static str, Value) {
    let parameters = json!({
        "type": "object",
        "properties": {
            "path": { "type": "string", "description": PATH },
            "content": { "type": "string", "description": "Text content to write." }
        },
        "required": ["path", "content"]
    });
    ("Creates or overwrites a file at the specified path with content.", parameters)
}

pub(super) fn bash_spec() -> (&'static str, Value) {
    let parameters = json!({
        "type": "object",
        "properties": {
            "command": { "type": "string", "description": "The command string to execute." },
            "timeout": {
                "type": "integer",
                "minimum": 1,
                "maximum": MAX_TIMEOUT_SECS,
                "description": format!("Seconds before the command is stopped; default {DEFAULT_TIMEOUT_SECS}.")
            }
        },
        "required": ["command"]
    });
    let description = "Runs a shell command, starting in the session directory. Output keeps the first and last 16 KB of each stream.";
    (description, parameters)
}

pub(super) async fn read_file(args: Value, env: &LocalExecEnv) -> Result<Value, ToolError> {
    #[derive(Deserialize)]
    struct Args {
        path: String,
    }
    let Args { path } = parse(args)?;
    Ok(Value::String(env.read_file(Path::new(&path)).await?))
}

pub(super) async fn write_file(args: Value, env: &LocalExecEnv) -> Result<Value, ToolError> {
    #[derive(Deserialize)]
    struct Args {
        path: String,
        content: String,
    }
    let Args { path, content } = parse(args)?;
    env.write_file(Path::new(&path), &content).await?;
    Ok(json!({ "success": true }))
}

pub(super) async fn bash(args: Value, env: &LocalExecEnv) -> Result<Value, ToolError> {
    #[derive(Deserialize)]
    struct Args {
        command: String,
        #[serde(default = "default_timeout")]
        timeout: u64,
    }
    let Args { command, timeout } = parse(args)?;
    if !(1..=MAX_TIMEOUT_SECS).contains(&timeout) {
        return Err(ToolError::Validation(format!("timeout must be from 1 to {MAX_TIMEOUT_SECS} seconds")));
    }
    let result = env.exec_command(&command, Duration::from_secs(timeout)).await?;
    let mut output = json!({ "exit_code": result.exit_code, "stdout": result.stdout, "stderr": result.stderr });
    if let Some(stop) = result.stop {
        output["stopped"] = Value::String(stop.to_string());
    }
    Ok(output)
}

fn default_timeout() -> u64 {
    DEFAULT_TIMEOUT_SECS
}

fn parse<T: DeserializeOwned>(args: Value) -> Result<T, ToolError> {
    serde_json::from_value(args).map_err(|e| ToolError::Validation(e.to_string()))
}
