use lemma_core::{ToolCall, ToolSpec};
use lemma_exec::tool::{ExecEnv, ToolOutput, ToolProgress, ToolRegistry};
use serde_json::Value;

#[derive(Debug, Clone, Copy)]
pub(crate) struct WebToolFilter {
    pub(crate) search: bool,
    pub(crate) fetch: bool,
}

#[derive(Debug)]
pub(crate) struct ToolRuntime<E> {
    pub(crate) registry: ToolRegistry<E>,
    pub(crate) env: E,
}

#[derive(Debug)]
pub(crate) struct ToolOutcome {
    pub(crate) content: String,
    pub(crate) details: Option<Value>,
    pub(crate) is_error: bool,
}

impl ToolOutcome {
    pub(crate) fn error(content: String) -> Self {
        Self {
            content,
            details: None,
            is_error: true,
        }
    }
}

impl<E: ExecEnv> ToolRuntime<E> {
    pub(crate) fn new(registry: ToolRegistry<E>, env: E) -> Self {
        Self { registry, env }
    }

    pub(crate) fn specs(&self, tool_calling: bool, web: WebToolFilter) -> Vec<ToolSpec> {
        if !tool_calling {
            return Vec::new();
        }
        self.registry
            .specs()
            .into_iter()
            .filter(|spec| {
                (web.search || spec.name != "web_search") && (web.fetch || spec.name != "web_fetch")
            })
            .collect()
    }

    pub(crate) async fn run(&self, call: &ToolCall, on_update: ToolProgress<'_>) -> ToolOutcome {
        if let Some(reason) = &call.invalid_arguments {
            return ToolOutcome::error(format!("invalid tool arguments: {reason}"));
        }
        let Some(tool) = self.registry.get(&call.name) else {
            return ToolOutcome::error(format!("tool not found: {}", call.name));
        };
        match tool
            .execute(Value::Object(call.arguments.clone()), &self.env, on_update)
            .await
        {
            Ok(ToolOutput { content, details }) => ToolOutcome {
                content,
                details,
                is_error: false,
            },
            Err(e) => ToolOutcome::error(e.to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use lemma_core::ToolCall;
    use lemma_exec::tool::{ExecCommandResult, ExecEnv, ReadFileTool, ToolError, ToolRegistry};
    use serde_json::{Map, json};

    use super::ToolRuntime;

    struct NoopEnv;

    impl ExecEnv for NoopEnv {
        async fn read_file(&self, path: &Path) -> Result<String, ToolError> {
            if path == Path::new("fail") {
                return Err(ToolError::Execution("failed".to_owned()));
            }
            Ok("ok".to_owned())
        }

        async fn write_file(&self, _path: &Path, _content: &str) -> Result<(), ToolError> {
            Ok(())
        }

        async fn exec_command(
            &self,
            _command: &str,
            _timeout: Duration,
            on_output: &(dyn Fn(&str) + Send + Sync),
        ) -> Result<ExecCommandResult, ToolError> {
            on_output("");
            Ok(ExecCommandResult {
                exit_code: Some(0),
                stdout: String::new(),
                stderr: String::new(),
                stop: None,
            })
        }
    }

    #[tokio::test]
    async fn run_covers_invalid_unknown_ok_and_failed_tool_calls() {
        let mut reg = ToolRegistry::new();
        reg.register(ReadFileTool);
        let runtime = ToolRuntime::new(reg, NoopEnv);
        let noop = |_: &str| {};
        let _ = runtime.env.write_file(Path::new("."), "").await;
        let _ = runtime
            .env
            .exec_command("", Duration::from_secs(1), &noop)
            .await;

        let invalid = ToolCall::from_raw_arguments("c1", "read_file", "not-json", None);
        let out_invalid = runtime.run(&invalid, &noop).await;
        assert!(out_invalid.is_error);
        assert!(out_invalid.content.starts_with("invalid tool arguments: "));

        let unknown = ToolCall::new("c2", "missing", Map::new());
        let out_unknown = runtime.run(&unknown, &noop).await;
        assert!(out_unknown.is_error);

        let mut ok_args = Map::new();
        ok_args.insert("path".to_owned(), json!("a.txt"));
        let ok_call = ToolCall::new("c3", "read_file", ok_args);
        let out_ok = runtime.run(&ok_call, &noop).await;
        assert!(!out_ok.is_error && out_ok.content == "ok");

        let mut fail_args = Map::new();
        fail_args.insert("path".to_owned(), json!("fail"));
        let fail_call = ToolCall::new("c4", "read_file", fail_args);
        let out_fail = runtime.run(&fail_call, &noop).await;
        assert!(out_fail.is_error);
        assert_eq!(
            out_fail.content,
            ToolError::Execution("failed".to_owned()).to_string()
        );
    }
}
