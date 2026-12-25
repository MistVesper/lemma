use std::collections::HashMap;
use std::mem;

use lemma_core::wire::{
    ContentBlock, Message, MessageRole, ThinkingBlock, ToolCallBlock, ToolResult, WebSearchBlock,
};

use crate::block_text;
use crate::step_id::step_id;
use crate::step_view::{StepLabel, StepState, StepView};
use crate::tool_argument;
use crate::tool_output;
use crate::turn_projection::TurnSource;

/// Steps of answered tool calls by message position and block index. Reading their arguments and
/// details once is enough, because neither changes.
pub(crate) type SettledCalls = HashMap<(usize, usize), StepView>;

/// The timeline of a turn in block order.
pub(crate) fn turn_steps(turn: &TurnSource<'_>, calls: &mut SettledCalls) -> Vec<StepView> {
    let mut timeline = Timeline::default();
    for (index, &position) in turn.answers.iter().enumerate() {
        if turn.tree.message(position).role == MessageRole::Assistant {
            let following = &turn.answers[index + 1..];
            push_settled_reply(&mut timeline, turn, position, following, calls);
        }
    }
    let Some(step) = turn.step() else {
        return timeline.steps;
    };
    for block in step.blocks() {
        let id = step_id(&step.id, block.index);
        match &block.content {
            ContentBlock::Thinking(thinking) => {
                let running = turn.open && thinking.finished_at.is_none();
                timeline.steps.push(thinking_step(id, thinking, running));
            }
            ContentBlock::WebSearch(search) => {
                let running = turn.open && block.searching;
                timeline.steps.push(search_step(id, search, running));
            }
            ContentBlock::Text(_) | ContentBlock::ToolCall(_) => {}
        }
    }
    timeline.steps
}

/// A call without a result runs, or waits to run, while its reply is the latest one of an open
/// turn.
fn push_settled_reply(
    timeline: &mut Timeline,
    turn: &TurnSource<'_>,
    position: usize,
    following: &[usize],
    calls: &mut SettledCalls,
) {
    let reply = turn.tree.message(position);
    let is_latest = turn.step().is_none()
        && !following
            .iter()
            .any(|&later| turn.tree.message(later).role == MessageRole::Assistant);
    for (block_index, block) in reply.blocks.iter().enumerate() {
        let id = step_id(&reply.id, block_index);
        match block {
            ContentBlock::Text(_) => {}
            ContentBlock::Thinking(thinking) => {
                timeline.steps.push(thinking_step(id, thinking, false));
            }
            ContentBlock::WebSearch(search) => {
                timeline.steps.push(search_step(id, search, false));
            }
            ContentBlock::ToolCall(call) => {
                let Some((message, result)) = turn.tree.call_result(following, &call.id) else {
                    let running = turn.open && is_latest;
                    timeline.steps.push(call_step(id, call, running));
                    continue;
                };
                let step = calls
                    .entry((position, block_index))
                    .or_insert_with(|| answered_step(id, call, message, result));
                timeline.push_answered(step.clone());
            }
        }
    }
}

#[derive(Debug, Default)]
struct Timeline {
    steps: Vec<StepView>,
    unhealed: Vec<usize>,
}

impl Timeline {
    /// Adds an answered call; a successful one heals the calls that failed before it.
    fn push_answered(&mut self, step: StepView) {
        if step.is_error {
            self.unhealed.push(self.steps.len());
        } else {
            for failed in mem::take(&mut self.unhealed) {
                self.steps[failed].self_healed = true;
            }
        }
        self.steps.push(step);
    }
}

fn thinking_step(id: String, thinking: &ThinkingBlock, running: bool) -> StepView {
    let first_line = thinking.thinking.trim_start().lines().next();
    StepView {
        id,
        label: StepLabel::Thinking,
        argument: first_line.unwrap_or_default().trim_end().to_owned(),
        plain_argument: true,
        state: StepState::running_if(running),
        started_at: thinking.started_at,
        finished_at: thinking.finished_at,
        via: None,
        is_error: false,
        self_healed: false,
    }
}

fn search_step(id: String, search: &WebSearchBlock, running: bool) -> StepView {
    tool_step(id, "web_search", search.query.clone(), running)
}

fn call_step(id: String, call: &ToolCallBlock, running: bool) -> StepView {
    let argument = tool_argument::tool_argument(&call.name, &call.arguments);
    tool_step(id, &call.name, argument, running)
}

fn answered_step(
    id: String,
    call: &ToolCallBlock,
    message: &Message,
    result: &ToolResult,
) -> StepView {
    let via = match call.name.as_str() {
        "web_search" | "web_fetch" => {
            let output = block_text::tool_output_text(&message.blocks);
            tool_output::read_tool_output(call, result, output).via
        }
        _ => None,
    };
    let step = call_step(id, call, false);
    let command_failed =
        step.label == StepLabel::Shell && tool_output::command_failed(result.details.as_deref());
    StepView {
        started_at: result.started_at,
        finished_at: result.finished_at,
        via,
        is_error: result.is_error || command_failed,
        ..step
    }
}

fn tool_step(id: String, name: &str, argument: String, running: bool) -> StepView {
    let label = StepLabel::of_tool(name);
    StepView {
        id,
        plain_argument: label == StepLabel::Search,
        label,
        argument: if argument.is_empty() {
            name.to_owned()
        } else {
            argument
        },
        state: StepState::running_if(running),
        started_at: None,
        finished_at: None,
        via: None,
        is_error: false,
        self_healed: false,
    }
}
