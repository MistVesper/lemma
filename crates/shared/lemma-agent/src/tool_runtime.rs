use lemma_core::ToolCall;
use lemma_tool::{ExecEnv, ToolOutput, ToolProgress, ToolRegistry};
use serde_json::Value;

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

    pub(crate) async fn run(&self, call: &ToolCall, on_update: ToolProgress<'_>) -> ToolOutcome {
        let Some(tool) = self.registry.get(&call.name) else {
            return ToolOutcome::error(format!("tool not found: {}", call.name));
        };
        match tool
            .execute(call.arguments.clone(), &self.env, on_update)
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
