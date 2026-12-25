use std::collections::BTreeMap;

use lemma_core::{ToolCall, ToolCallReplay};

use crate::error;
use crate::model_error::ModelError;
use crate::stream_event::StreamEvent;

use super::event::OutputItem;

const MAX_TOOL_CALLS_PER_STEP: usize = 128;
const UNINDEXED_BASE: u32 = 1 << 30;

pub(super) struct ToolSlots {
    next_unindexed: u32,
    tools: BTreeMap<u32, ToolAcc>,
    pub(super) called_tool: bool,
}

impl Default for ToolSlots {
    fn default() -> Self {
        Self {
            next_unindexed: UNINDEXED_BASE,
            tools: BTreeMap::new(),
            called_tool: false,
        }
    }
}

#[derive(Default)]
struct ToolAcc {
    item_id: String,
    call_id: String,
    name: String,
    args: String,
    started: bool,
    ended: bool,
}

impl ToolAcc {
    fn update(&mut self, id: Option<String>, call_id: Option<String>, name: Option<String>) {
        if let Some(id) = id.filter(|s| !s.is_empty()) {
            self.item_id = id;
        }
        if let Some(call_id) = call_id.filter(|s| !s.is_empty()) {
            self.call_id = call_id;
        }
        if let Some(name) = name.filter(|s| !s.is_empty()) {
            self.name = name;
        }
    }
}

impl ToolSlots {
    fn slot(
        &mut self,
        output_index: Option<u32>,
        item_id: Option<&str>,
    ) -> Result<&mut ToolAcc, ModelError> {
        let key = if let Some(index) = output_index {
            index
        } else if let Some(id) = item_id.filter(|s| !s.is_empty())
            && let Some((&found, _)) = self.tools.iter().find(|(_, acc)| acc.item_id == id)
        {
            found
        } else {
            let allocated = self.next_unindexed;
            self.next_unindexed = self.next_unindexed.saturating_add(1);
            allocated
        };
        if !self.tools.contains_key(&key) && self.tools.len() >= MAX_TOOL_CALLS_PER_STEP {
            return Err(error::internal(format!(
                "tool calls exceed {MAX_TOOL_CALLS_PER_STEP} per step"
            )));
        }
        Ok(self.tools.entry(key).or_default())
    }

    fn end_tool(acc: &mut ToolAcc, final_args: Option<String>) -> StreamEvent {
        acc.ended = true;
        let raw = final_args
            .filter(|a| !a.is_empty())
            .unwrap_or_else(|| acc.args.clone());
        let replay = (!acc.item_id.is_empty()).then_some(ToolCallReplay::OpenAiResponses {
            item_id: acc.item_id.clone(),
        });
        StreamEvent::ToolCallEnd {
            call: ToolCall::from_raw_arguments(acc.call_id.clone(), acc.name.clone(), &raw, replay),
        }
    }

    pub(super) fn item_added(
        &mut self,
        output_index: Option<u32>,
        item: OutputItem,
    ) -> Result<Vec<StreamEvent>, ModelError> {
        let mut started_call = false;
        let events = {
            let acc = self.slot(output_index, item.id.as_deref())?;
            acc.update(item.id, item.call_id, item.name);
            let mut out = Vec::new();
            if !acc.started && !acc.call_id.is_empty() && !acc.name.is_empty() {
                acc.started = true;
                started_call = true;
                out.push(StreamEvent::ToolCallStart {
                    id: acc.call_id.clone(),
                    name: acc.name.clone(),
                });
            }
            if let Some(fragment) = item.arguments.filter(|a| !a.is_empty()) {
                acc.args.push_str(&fragment);
                if acc.started {
                    out.push(StreamEvent::ToolCallDelta { delta: fragment });
                }
            }
            out
        };
        if started_call {
            self.called_tool = true;
        }
        Ok(events)
    }

    pub(super) fn item_done(
        &mut self,
        output_index: Option<u32>,
        item: OutputItem,
    ) -> Result<Vec<StreamEvent>, ModelError> {
        let mut ended_call = false;
        let events = {
            let acc = self.slot(output_index, item.id.as_deref())?;
            acc.update(item.id, item.call_id, item.name);
            let mut out = Vec::new();
            if !acc.started && !acc.call_id.is_empty() && !acc.name.is_empty() {
                acc.started = true;
                out.push(StreamEvent::ToolCallStart {
                    id: acc.call_id.clone(),
                    name: acc.name.clone(),
                });
                if let Some(args) = item.arguments.as_ref().filter(|a| !a.is_empty()) {
                    out.push(StreamEvent::ToolCallDelta {
                        delta: args.clone(),
                    });
                }
            }
            if !acc.ended && !acc.call_id.is_empty() && !acc.name.is_empty() {
                ended_call = true;
                out.push(Self::end_tool(acc, item.arguments));
            }
            out
        };
        if ended_call {
            self.called_tool = true;
        }
        Ok(events)
    }

    pub(super) fn delta(
        &mut self,
        output_index: Option<u32>,
        item_id: Option<&str>,
        fragment: String,
    ) -> Result<Vec<StreamEvent>, ModelError> {
        let acc = self.slot(output_index, item_id)?;
        acc.args.push_str(&fragment);
        Ok(acc
            .started
            .then_some(StreamEvent::ToolCallDelta { delta: fragment })
            .into_iter()
            .collect())
    }

    pub(super) fn end_pending(&mut self, events: &mut Vec<StreamEvent>) {
        for acc in self.tools.values_mut() {
            if acc.started && !acc.ended {
                events.push(Self::end_tool(acc, None));
            }
        }
    }
}
