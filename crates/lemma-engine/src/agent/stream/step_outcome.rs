use chrono::{DateTime, Utc};
use lemma_core::{ContentBlock, Failure, StopReason, Usage};

#[derive(Debug, Clone)]
pub(crate) enum StepEnd {
    Completed,
    Failed(Failure),
    Aborted,
}

#[derive(Debug)]
pub(crate) struct StepOutcome {
    pub(crate) blocks: Vec<ContentBlock>,
    pub(crate) stop_reason: StopReason,
    pub(crate) usage: Option<Usage>,
    pub(crate) end: StepEnd,
    pub(crate) ended_at: DateTime<Utc>,
}

impl StepOutcome {
    /// Outcome of a step that never reached the model.
    pub(crate) fn empty(end: StepEnd, ended_at: DateTime<Utc>) -> Self {
        let stop_reason = match end {
            StepEnd::Aborted => StopReason::Aborted,
            StepEnd::Completed | StepEnd::Failed(_) => StopReason::Stop,
        };
        Self {
            blocks: Vec::new(),
            stop_reason,
            usage: None,
            end,
            ended_at,
        }
    }

    pub(crate) fn calls_tools(&self, tool_calling: bool) -> bool {
        matches!(self.end, StepEnd::Completed)
            && tool_calling
            && self.stop_reason == StopReason::ToolUse
            && self
                .blocks
                .iter()
                .any(|block| matches!(block, ContentBlock::ToolCall(_)))
    }

    pub(crate) fn finish_thinking(&mut self) {
        for block in &mut self.blocks {
            if let ContentBlock::Thinking(thinking) = block
                && thinking.started_at.is_some()
                && thinking.finished_at.is_none()
            {
                thinking.finished_at = Some(self.ended_at);
            }
        }
    }
}
