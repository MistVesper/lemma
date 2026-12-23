use crate::question::Question;
use crate::step_id;
use crate::streamed_output::StreamedOutput;
use crate::streaming_step::StreamingStep;

/// What the engine has not settled of the last turn, shown after the settled path.
#[derive(Debug, Default)]
pub(crate) struct LiveTail {
    pub(crate) question: Option<Question>,
    pub(crate) step: Option<StreamingStep>,
    pub(crate) tools: Vec<RunningTool>,
}

/// A tool call whose result has not settled.
#[derive(Debug)]
pub(crate) struct RunningTool {
    pub(crate) call_id: String,
    pub(crate) step_id: String,
    pub(crate) output: StreamedOutput,
}

impl LiveTail {
    pub(crate) fn asking(question: Question) -> Self {
        Self {
            question: Some(question),
            ..Self::default()
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.question.is_none() && self.step.is_none() && self.tools.is_empty()
    }

    /// Whether the content of step `step_id` is still streaming.
    pub(crate) fn streams_step(&self, step_id: &str) -> bool {
        let message_id = step_id::split_step_id(step_id).map(|(message_id, _)| message_id);
        self.tools.iter().any(|tool| tool.step_id == step_id)
            || self
                .step
                .as_ref()
                .is_some_and(|step| message_id == Some(step.id.as_str()))
    }
}
