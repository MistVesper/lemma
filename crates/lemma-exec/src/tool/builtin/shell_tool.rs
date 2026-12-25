use std::path::PathBuf;
use std::time::Duration;

use lemma_core::ToolSpec;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::tool::definition::{BoxToolFuture, Tool, ToolOutput, ToolProgress};
use crate::tool::exec_env::{ExecCommandResult, ExecEnv};
use crate::tool::tool_error::ToolError;

const DEFAULT_TIMEOUT_SECS: u64 = 300;
const MAX_TIMEOUT_SECS: u64 = 3600;

#[derive(Deserialize)]
struct ShellArgs {
    command: String,
    workdir: Option<PathBuf>,
    #[serde(default = "default_timeout")]
    timeout: u64,
}

fn default_timeout() -> u64 {
    DEFAULT_TIMEOUT_SECS
}

/// Tool that runs a shell command in a session directory.
#[derive(Debug)]
pub struct ShellTool;

impl<E: ExecEnv> Tool<E> for ShellTool {
    fn spec(&self) -> ToolSpec {
        ToolSpec {
            name: "shell".to_string(),
            description: "Runs a command in the shell named in <environment_context>, starting in \
                          `workdir`. Output keeps the first and last 16 KB of each stream."
                .to_string(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "command": {
                        "type": "string",
                        "description": "The command string to execute."
                    },
                    "workdir": {
                        "type": "string",
                        "description": "Working directory for the command. Optional when the \
                                        session has one directory; required absolute path inside \
                                        one of the session directories when multiple directories \
                                        are bound."
                    },
                    "timeout": {
                        "type": "integer",
                        "minimum": 1,
                        "maximum": MAX_TIMEOUT_SECS,
                        "description": format!(
                            "Seconds before the command is stopped; default {DEFAULT_TIMEOUT_SECS}."
                        )
                    }
                },
                "required": ["command"]
            }),
        }
    }

    fn execute<'exec>(
        &'exec self,
        args: Value,
        env: &'exec E,
        on_update: ToolProgress<'exec>,
    ) -> BoxToolFuture<'exec> {
        Box::pin(async move {
            let parsed: ShellArgs =
                serde_json::from_value(args).map_err(|e| ToolError::Validation(e.to_string()))?;
            if !(1..=MAX_TIMEOUT_SECS).contains(&parsed.timeout) {
                return Err(ToolError::Validation(format!(
                    "timeout must be from 1 to {MAX_TIMEOUT_SECS} seconds"
                )));
            }
            let timeout = Duration::from_secs(parsed.timeout);
            let res = env
                .exec_command(
                    &parsed.command,
                    parsed.workdir.as_deref(),
                    timeout,
                    on_update,
                )
                .await?;
            let content = format_output(&res);
            let mut details = json!({
                "exit_code": res.exit_code,
                "stdout": res.stdout,
                "stderr": res.stderr,
            });
            if let Some(stop) = res.stop {
                details["stopped"] = Value::String(stop.to_string());
            }
            Ok(ToolOutput {
                content,
                details: Some(details),
            })
        })
    }
}

fn format_output(res: &ExecCommandResult) -> String {
    let mut sections = Vec::new();
    if !res.stdout.is_empty() {
        sections.push(res.stdout.clone());
    }
    if !res.stderr.is_empty() {
        sections.push(format!("stderr:\n{}", res.stderr));
    }
    if let Some(stop) = res.stop {
        sections.push(format!("stopped: {stop}"));
    }
    if let Some(code) = res.exit_code {
        sections.push(format!("exit_code: {code}"));
    }
    sections.join("\n")
}
