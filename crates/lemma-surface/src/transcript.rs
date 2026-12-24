use lemma_core::Failure;
use lemma_core::wire::{
    BlockDelta, Message, MessageRole, MessageStatus, StepStart, ToolCallOutput, ToolCallStart,
    TurnStart, WebSearchBlock, WebSearchStart,
};

use crate::client_failure::ClientFailure;
use crate::live_tail::{LiveTail, RunningTool};
use crate::message_tree::MessageTree;
use crate::model_choice::ModelChoice;
use crate::question::Question;
use crate::step_id;
use crate::streamed_output::StreamedOutput;
use crate::streaming_step::StreamingStep;
use crate::touched::Touched;

/// The settled messages and what follows them on screen.
///
/// Events add to the tail only what the tree has not settled, so replaying a run over a snapshot
/// that already holds its messages leaves them in place.
#[derive(Debug, Default)]
pub(crate) struct Transcript {
    pub(crate) tree: MessageTree,
    pub(crate) tail: LiveTail,
    /// Why the last turn ended, when no settled reply records it.
    pub(crate) failure: Option<ClientFailure>,
}

impl Transcript {
    /// Drops what an ended turn left behind without settling it.
    pub(crate) fn drop_remains(&mut self) {
        self.tail = LiveTail::default();
        self.failure = None;
    }

    pub(crate) fn ask(&mut self, question: Question) {
        self.failure = None;
        self.tail = LiveTail::asking(question);
    }

    pub(crate) fn start_turn(&mut self, turn: TurnStart, at: i64) {
        if self.tree.find(&turn.message_id).is_some() {
            self.drop_remains();
            self.tree.select(Some(&turn.message_id));
            return;
        }
        let shown = self.tail.question.as_ref();
        if shown.is_some_and(|question| question.id.as_deref() == Some(&turn.message_id)) {
            return;
        }
        self.tree.select(turn.parent_id.as_deref());
        self.ask(Question::accepted(turn.message_id, turn.content, at));
    }

    pub(crate) fn start_step(&mut self, step: StepStart, at: i64) {
        self.tail.tools.clear();
        if self.tree.find(&step.message_id).is_some() {
            self.tail.step = None;
            self.tree.select(Some(&step.message_id));
            return;
        }
        self.tail.step = Some(StreamingStep::new(step, at));
    }

    pub(crate) fn append_text(&mut self, delta: BlockDelta, at: i64) -> Touched {
        self.stream(|step| {
            step.append_text(delta, at);
            Touched::TURNS
        })
    }

    pub(crate) fn append_thinking(&mut self, delta: BlockDelta, at: i64) -> Touched {
        self.stream(|step| {
            if step.append_thinking(delta, at) {
                Touched::TURNS.and(Touched::LIVE_DETAIL)
            } else {
                Touched::LIVE_DETAIL
            }
        })
    }

    pub(crate) fn start_search(&mut self, search: WebSearchStart, at: i64) -> Touched {
        self.stream(|step| {
            step.start_search(search, at);
            Touched::ALL
        })
    }

    pub(crate) fn finish_search(&mut self, search: WebSearchBlock, at: i64) -> Touched {
        self.stream(|step| {
            step.finish_search(search, at);
            Touched::ALL
        })
    }

    pub(crate) fn start_tool(&mut self, call: ToolCallStart) {
        if self.tree.leaf_has_result(&call.call_id) {
            return;
        }
        let Some(reply) = self.settled_replies().next() else {
            return;
        };
        let step_id = step_id::step_id(&reply.id, call.block_index);
        self.tail.tools.push(RunningTool {
            call_id: call.call_id,
            step_id,
            output: StreamedOutput::default(),
        });
    }

    pub(crate) fn append_output(&mut self, update: &ToolCallOutput) -> Touched {
        let mut tools = self.tail.tools.iter_mut();
        let Some(tool) = tools.find(|tool| tool.call_id == update.call_id) else {
            return Touched::NOTHING;
        };
        tool.output.push(&update.output_delta);
        Touched::LIVE_DETAIL
    }

    pub(crate) fn settle(&mut self, message: Message) {
        let id = Some(message.id.as_str());
        self.tail
            .question
            .take_if(|question| question.id.as_deref() == id);
        self.tail.step.take_if(|step| Some(step.id.as_str()) == id);
        if let Some(result) = &message.tool_result {
            self.tail
                .tools
                .retain(|tool| tool.call_id != result.tool_call_id);
        }
        self.tree.settle(message);
    }

    /// Ends the last turn with `failure`, which its settled reply already records unless the
    /// engine could not store one.
    pub(crate) fn fail(&mut self, failure: Failure) {
        let leaf = self.tree.path().last().map(|&leaf| self.tree.message(leaf));
        let recorded = self.tail.is_empty()
            && leaf.is_some_and(|leaf| {
                leaf.role == MessageRole::Assistant && leaf.status == MessageStatus::Error
            });
        if !recorded {
            self.failure = Some(ClientFailure::Answered(failure));
        }
    }

    /// Model of the latest reply on the active path that names one.
    pub(crate) fn last_model(&self) -> Option<ModelChoice> {
        if let Some(step) = &self.tail.step {
            return Some(ModelChoice {
                provider_id: step.provider_id.clone(),
                model: step.model.clone(),
            });
        }
        self.settled_replies().find_map(|reply| {
            Some(ModelChoice {
                provider_id: reply.provider_id.clone()?,
                model: reply.model.clone()?,
            })
        })
    }

    /// Prompt tokens of the latest settled reply on the active path that reported them.
    pub(crate) fn context_tokens(&self) -> Option<i64> {
        self.settled_replies()
            .find_map(|reply| Some(reply.usage?.input))
    }

    /// Settled replies on the active path, latest first.
    fn settled_replies(&self) -> impl Iterator<Item = &Message> {
        self.tree
            .path()
            .iter()
            .rev()
            .map(|&position| self.tree.message(position))
            .filter(|message| message.role == MessageRole::Assistant)
    }

    fn stream(&mut self, update: impl FnOnce(&mut StreamingStep) -> Touched) -> Touched {
        self.tail.step.as_mut().map_or(Touched::NOTHING, update)
    }
}
