use lemma_core::wire::{ContentBlock, Message, MessageRole, MessageStatus};
use lemma_core::{Failure, FailureReason, Usage};

use crate::block_text;
use crate::client_failure::ClientFailure;
use crate::live_tail::LiveTail;
use crate::message_tree::MessageTree;
use crate::question::Question;
use crate::step_summary::StepSummary;
use crate::streaming_step::StreamingStep;
use crate::turn_steps::{self, SettledCalls};
use crate::turn_view::{ReplyView, TurnState, TurnView};

/// One turn of the active path.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TurnSource<'turn> {
    pub(crate) tree: &'turn MessageTree,
    /// Positions of the settled replies and tool results that follow the question.
    pub(crate) answers: &'turn [usize],
    /// What has not settled; only the last turn has any.
    pub(crate) tail: Option<&'turn LiveTail>,
    pub(crate) open: bool,
    /// Why the turn ended, when no settled reply records it.
    pub(crate) failure: Option<&'turn ClientFailure>,
}

impl<'turn> TurnSource<'turn> {
    pub(crate) fn closed(tree: &'turn MessageTree, answers: &'turn [usize]) -> Self {
        Self {
            tree,
            answers,
            tail: None,
            open: false,
            failure: None,
        }
    }

    pub(crate) fn step(&self) -> Option<&'turn StreamingStep> {
        self.tail.and_then(|tail| tail.step.as_ref())
    }

    /// The view of the turn that answers `question`.
    pub(crate) fn view(&self, question: Question, calls: &mut SettledCalls) -> TurnView {
        let steps = turn_steps::turn_steps(self, calls);
        let settled = self.last_settled_reply();
        let reply = match self.step() {
            Some(step) => Some(streaming_reply(step, question.asked_at)),
            None => settled.map(|reply| settled_reply(reply, question.asked_at)),
        };
        let has_content = match self.step() {
            Some(step) => !step.blocks().is_empty(),
            None => settled.is_some_and(|reply| !reply.blocks.is_empty()),
        };
        let settled_usages = self
            .answers
            .iter()
            .filter_map(|&position| self.tree.message(position).usage);
        TurnView {
            key: question.key,
            question_id: question.id,
            question: question.text,
            asked_at: question.asked_at,
            state: self.state(settled),
            pending: self.open && !has_content,
            reply,
            usage: Usage::sum(settled_usages),
            summary: StepSummary::of(&steps),
            steps,
        }
    }

    /// Whether the last content of the turn is reply text. Every other block is a step.
    pub(crate) fn ends_with_text(&self) -> bool {
        let streaming = self.step().into_iter().flat_map(StreamingStep::blocks);
        let settled = self
            .answers
            .iter()
            .rev()
            .map(|&position| self.tree.message(position))
            .filter(|message| message.role == MessageRole::Assistant)
            .flat_map(|reply| reply.blocks.iter().rev());
        streaming
            .rev()
            .map(|block| &block.content)
            .chain(settled)
            .find(|block| !matches!(block, ContentBlock::Text(text) if text.is_empty()))
            .is_some_and(|block| matches!(block, ContentBlock::Text(_)))
    }

    fn state(&self, settled: Option<&Message>) -> TurnState {
        if self.open {
            return TurnState::Open;
        }
        if let Some(failure) = self.failure {
            return TurnState::Failed(failure.clone());
        }
        if self.step().is_some() {
            return TurnState::Aborted;
        }
        let Some(reply) = settled else {
            return TurnState::Unanswered;
        };
        match reply.status {
            MessageStatus::Done => TurnState::Done,
            MessageStatus::Aborted => TurnState::Aborted,
            MessageStatus::Error => {
                TurnState::Failed(ClientFailure::Answered(message_failure(reply)))
            }
        }
    }

    fn last_settled_reply(&self) -> Option<&'turn Message> {
        self.answers
            .iter()
            .rev()
            .map(|&position| self.tree.message(position))
            .find(|message| message.role == MessageRole::Assistant)
    }
}

/// Why the failed `reply` failed.
pub(crate) fn message_failure(reply: &Message) -> Failure {
    reply
        .failure
        .clone()
        .unwrap_or_else(|| Failure::new(FailureReason::Internal, String::new()))
}

fn settled_reply(reply: &Message, asked_at: i64) -> ReplyView {
    ReplyView {
        message_id: reply.id.clone(),
        text: block_text::message_text(&reply.blocks),
        provider_id: reply.provider_id.clone(),
        model: reply.model.clone(),
        elapsed_ms: elapsed_ms(asked_at, &reply.blocks, reply.created_at),
        content_filtered: reply.content_filtered,
    }
}

fn streaming_reply(step: &StreamingStep, asked_at: i64) -> ReplyView {
    let blocks = || step.blocks().iter().map(|block| &block.content);
    ReplyView {
        message_id: step.id.clone(),
        text: block_text::message_text(blocks()),
        provider_id: Some(step.provider_id.clone()),
        model: Some(step.model.clone()),
        elapsed_ms: elapsed_ms(asked_at, blocks(), step.created_at),
        content_filtered: false,
    }
}

fn elapsed_ms<'block>(
    asked_at: i64,
    blocks: impl IntoIterator<Item = &'block ContentBlock>,
    created_at: i64,
) -> Option<i64> {
    let last_thinking = blocks.into_iter().filter_map(|block| match block {
        ContentBlock::Thinking(thinking) => Some(thinking),
        ContentBlock::Text(_) | ContentBlock::ToolCall(_) | ContentBlock::WebSearch(_) => None,
    });
    let ended_at = last_thinking
        .last()
        .and_then(|thinking| thinking.finished_at)
        .unwrap_or(created_at);
    Some(ended_at.saturating_sub(asked_at)).filter(|&elapsed| elapsed > 0)
}
