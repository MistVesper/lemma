use crate::model::ToolCall;
use crate::tool::{LocalExecEnv, Tool};

/// The tools offered to the model, in offer order, and the directory they run in.
#[derive(Debug)]
pub struct ToolRuntime {
    pub tools: Vec<Tool>,
    pub env: LocalExecEnv,
}

pub(crate) struct ToolOutcome {
    pub(crate) text: String,
    pub(crate) is_error: bool,
}

impl ToolRuntime {
    pub fn new(tools: Vec<Tool>, env: LocalExecEnv) -> Self {
        Self { tools, env }
    }

    /// A result reaches the model as pretty-printed JSON, an error as its message.
    pub(crate) async fn run(&self, call: &ToolCall) -> ToolOutcome {
        let Some(tool) = self.tools.iter().find(|tool| tool.name() == call.name) else {
            return ToolOutcome { text: format!("tool not found: {}", call.name), is_error: true };
        };
        match tool.execute(call.arguments.clone(), &self.env).await {
            Ok(value) => ToolOutcome { text: format!("{value:#}"), is_error: false },
            Err(e) => ToolOutcome { text: e.to_string(), is_error: true },
        }
    }
}
