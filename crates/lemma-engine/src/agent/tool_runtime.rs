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
