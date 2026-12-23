use lemma_core::wire::ContentBlock;

use crate::block_text;
use crate::step_detail::{DetailPatch, StepDetail, WebDetail};
use crate::step_id;
use crate::tool_output;
use crate::transcript::Transcript;

/// The step whose detail the client shows.
#[derive(Debug)]
pub(crate) struct Inspection {
    pub(crate) step_id: String,
    sent: Option<StepDetail>,
}

impl Inspection {
    pub(crate) fn new(step_id: String) -> Self {
        Self {
            step_id,
            sent: None,
        }
    }

    /// The change that brings the client to the detail `transcript` holds now; `None` when it is
    /// unchanged or the active path no longer has the step.
    pub(crate) fn patch(&mut self, transcript: &Transcript) -> Option<DetailPatch> {
        let current = step_detail(transcript, &self.step_id);
        let patch = current
            .as_ref()
            .and_then(|current| change(self.sent.as_ref(), current));
        self.sent = current;
        patch
    }
}

fn change(sent: Option<&StepDetail>, current: &StepDetail) -> Option<DetailPatch> {
    let appended = match (sent, current) {
        (Some(StepDetail::Prose(before)), StepDetail::Prose(now))
        | (Some(StepDetail::Output(before)), StepDetail::Output(now)) => {
            now.strip_prefix(before.as_str())
        }
        _ => None,
    };
    match appended {
        Some("") => None,
        Some(text) => Some(DetailPatch::Append(text.to_owned())),
        None => (sent != Some(current)).then(|| DetailPatch::Replace(current.clone())),
    }
}

fn step_detail(transcript: &Transcript, step_id: &str) -> Option<StepDetail> {
    let Transcript { tree, tail, .. } = transcript;
    let (message_id, block_index) = step_id::split_step_id(step_id)?;
    if let Some(step) = tail.step.as_ref().filter(|step| step.id == message_id) {
        let mut blocks = step.blocks().iter();
        let block = blocks.find(|block| usize::try_from(block.index) == Ok(block_index))?;
        return block_detail(&block.content);
    }
    let path = tree.path();
    let index = path
        .iter()
        .position(|&position| tree.message(position).id == message_id)?;
    let block = tree.message(path[index]).blocks.get(block_index)?;
    let ContentBlock::ToolCall(call) = block else {
        return block_detail(block);
    };
    if let Some((message, result)) = tree.call_result(&path[index + 1..], &call.id) {
        let output = block_text::tool_output_text(&message.blocks);
        return Some(tool_output::read_tool_output(call, result, output).detail);
    }
    let running = tail.tools.iter().find(|tool| tool.step_id == step_id);
    let output = running.map_or_else(String::new, |tool| tool.output.text());
    Some(StepDetail::Output(output))
}

fn block_detail(block: &ContentBlock) -> Option<StepDetail> {
    match block {
        ContentBlock::Thinking(thinking) => Some(StepDetail::Prose(thinking.thinking.clone())),
        ContentBlock::WebSearch(search) => Some(StepDetail::Web(WebDetail {
            note: None,
            sources: search.sources.clone(),
        })),
        ContentBlock::Text(_) | ContentBlock::ToolCall(_) => None,
    }
}
