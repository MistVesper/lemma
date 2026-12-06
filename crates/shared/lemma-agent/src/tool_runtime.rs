use lemma_core::ToolCall;
use lemma_tool::{ExecEnv, ToolRegistry};

#[derive(Debug)]
pub(crate) struct ToolRuntime<E> {
    pub(crate) registry: ToolRegistry<E>,
    pub(crate) env: E,
}

pub(crate) struct ToolOutcome {
    pub(crate) text: String,
    pub(crate) is_error: bool,
}

impl ToolOutcome {
    fn error(text: String) -> Self {
        Self {
            text,
            is_error: true,
        }
    }
}

impl<E: ExecEnv> ToolRuntime<E> {
    pub(crate) fn new(registry: ToolRegistry<E>, env: E) -> Self {
        Self { registry, env }
    }

    pub(crate) async fn run(&self, call: &ToolCall) -> ToolOutcome {
        let Some(tool) = self.registry.get(&call.name) else {
            return ToolOutcome::error(format!("tool not found: {}", call.name));
        };
        match tool.execute(call.arguments.clone(), &self.env).await {
            Ok(value) => ToolOutcome {
                text: format!("{value:#}"),
                is_error: false,
            },
            Err(e) => ToolOutcome::error(e.to_string()),
        }
    }
}
