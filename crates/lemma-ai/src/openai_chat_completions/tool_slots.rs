use std::collections::BTreeMap;

use lemma_core::ToolCall;

use crate::error;
use crate::model_error::ModelError;
use crate::stream_event::StreamEvent;

use super::stream_chunk::RawToolCall;

/// First slot of tool calls streamed without an index, above every index an endpoint sends.
const UNINDEXED_BASE: u32 = 1 << 30;

/// The tool calls of one reply, assembled from their streamed fragments.
pub(super) struct ToolSlots {
    next_unindexed: u32,
    tools: BTreeMap<u32, ToolAcc>,
}

impl Default for ToolSlots {
    fn default() -> Self {
        Self {
            next_unindexed: UNINDEXED_BASE,
            tools: BTreeMap::new(),
        }
    }
}

#[derive(Default)]
struct ToolAcc {
    id: String,
    name: String,
    args: String,
    started: bool,
    ended: bool,
}

impl ToolSlots {
    /// Adds one fragment, skipping the calls DeepSeek runs on its servers. `is_complete` ends
    /// the call at once.
    pub(super) fn push(
        &mut self,
        call: RawToolCall,
        is_complete: bool,
        events: &mut Vec<StreamEvent>,
    ) -> Result<(), ModelError> {
        if matches!(
            call.kind.as_deref(),
            Some("deepseek_web_search" | "deepseek_read_url")
        ) || matches!(
            call.function.as_ref().and_then(|f| f.name.as_deref()),
            Some("deepseek_web_search" | "deepseek_read_url")
        ) {
            return Ok(());
        }
        let id = call.id.filter(|id| !id.is_empty());
        let index = match call.index {
            Some(index) => index,
            None => self.unindexed_slot(id.as_deref())?,
        };
        let acc = self.tools.entry(index).or_default();
        if let Some(id) = id {
            acc.id = id;
        }
        let fragment = match call.function {
            Some(f) => {
                if let Some(name) = f.name {
                    acc.name = name;
                }
                f.arguments.filter(|a| !a.is_empty())
            }
            None => None,
        };
        if !acc.started && !acc.id.is_empty() && !acc.name.is_empty() {
            acc.started = true;
            events.push(StreamEvent::ToolCallStart {
                id: acc.id.clone(),
                name: acc.name.clone(),
            });
        }
        if let Some(fragment) = fragment {
            acc.args.push_str(&fragment);
            if acc.started {
                events.push(StreamEvent::ToolCallDelta { delta: fragment });
            }
        }
        if is_complete && acc.started && !acc.ended {
            events.push(acc.end());
        }
        Ok(())
    }

    pub(super) fn has_started(&self) -> bool {
        self.tools.values().any(|acc| acc.started)
    }

    pub(super) fn end_pending(&mut self, events: &mut Vec<StreamEvent>) {
        for acc in self.tools.values_mut() {
            if acc.started && !acc.ended {
                events.push(acc.end());
            }
        }
    }

    /// The slot of a fragment without an index: the call `id` names, or the latest unindexed
    /// call when the fragment has no id.
    fn unindexed_slot(&mut self, id: Option<&str>) -> Result<u32, ModelError> {
        let known = match id {
            Some(id) => self.tools.iter().find(|(_, acc)| acc.id == id),
            None => self
                .tools
                .range(UNINDEXED_BASE..self.next_unindexed)
                .next_back(),
        };
        if let Some((&slot, _)) = known {
            return Ok(slot);
        }
        let slot = self.next_unindexed;
        self.next_unindexed = slot.checked_add(1).ok_or_else(|| {
            error::endpoint_mismatch("unindexed tool calls overflow u32".to_owned())
        })?;
        Ok(slot)
    }
}

impl ToolAcc {
    fn end(&mut self) -> StreamEvent {
        self.ended = true;
        StreamEvent::ToolCallEnd {
            call: ToolCall::from_raw_arguments(
                self.id.clone(),
                self.name.clone(),
                &self.args,
                None,
            ),
        }
    }
}
