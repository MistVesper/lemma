use chrono::{DateTime, Utc};
use lemma_core::{ContentBlock, StopReason, Usage};
use lemma_proto::lemma::v1::Failure;

pub(crate) enum StepEnd {
    Completed,
    Failed(Failure),
    Aborted,
}

pub(crate) struct StepOutcome {
    pub(crate) blocks: Vec<ContentBlock>,
    pub(crate) stop_reason: StopReason,
    pub(crate) usage: Option<Usage>,
    pub(crate) end: StepEnd,
    pub(crate) ended_at: DateTime<Utc>,
}

impl StepOutcome {
    pub(crate) fn calls_tools(&self, tool_calling: bool) -> bool {
        matches!(self.end, StepEnd::Completed)
            && tool_calling
            && self.stop_reason == StopReason::ToolUse
            && self
                .blocks
                .iter()
                .any(|block| matches!(block, ContentBlock::ToolCall(_)))
    }

    pub(crate) fn finish_thinking(&mut self, at: DateTime<Utc>) {
        for block in &mut self.blocks {
            if let ContentBlock::Thinking(thinking) = block
                && thinking.started_at.is_some()
                && thinking.finished_at.is_none()
            {
                thinking.finished_at = Some(at);
            }
        }
    }
}
