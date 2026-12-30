#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::BTreeMap;
use std::mem;

use lemma_core::ToolCall;
use uuid::Uuid;

use crate::error;
use crate::model_error::ModelError;
use crate::stream_event::StreamEvent;

use super::stream_chunk::RawToolCall;

/// First slot of tool calls streamed without an index, above every index an endpoint sends.
const UNINDEXED_BASE: u32 = 1 << 30;

/// The tool calls of one reply, assembled from their streamed fragments.
pub(super) struct ToolSlots {
    step: u32,
    next_unindexed: u32,
    tools: BTreeMap<u32, ToolSlot>,
}

/// One tool call of the reply.
enum ToolSlot {
    /// Waits for an id and a name, keeping the fragments that arrived before them.
    Pending {
        id: String,
        name: String,
        args: String,
    },
    /// Announced to the reader and still receiving arguments.
    Started {
        id: String,
        name: String,
        args: String,
    },
    /// Reported in full; `id` still claims late fragments without an index.
    Ended { id: String },
    /// Run by DeepSeek on its servers, so its fragments are dropped.
    ServerRun { id: String },
}

impl ToolSlots {
    pub(super) fn new(step: u32) -> Self {
        Self {
            step,
            next_unindexed: UNINDEXED_BASE,
            tools: BTreeMap::new(),
        }
    }

    /// Adds one fragment, dropping the calls DeepSeek runs on its servers. `is_complete` ends
    /// the call at once.
    pub(super) fn push(
        &mut self,
        call: RawToolCall,
        is_complete: bool,
        events: &mut Vec<StreamEvent>,
    ) -> Result<(), ModelError> {
        let id = call.id.filter(|id| !id.is_empty());
        let index = match call.index {
            Some(index) => index,
            None => self.unindexed_slot(id.as_deref())?,
        };
        let (name, fragment) = match call.function {
            Some(function) => (
                function.name.filter(|name| !name.is_empty()),
                function.arguments.filter(|args| !args.is_empty()),
            ),
            None => (None, None),
        };
        let slot = self.tools.entry(index).or_default();
        if is_server_tool(call.kind.as_deref()) || is_server_tool(name.as_deref()) {
            *slot = ToolSlot::ServerRun {
                id: id.unwrap_or_default(),
            };
            return Ok(());
        }
        slot.receive(id, name, fragment, events);
        if is_complete {
            slot.settle(self.step, index, events)?;
        }
        Ok(())
    }

    pub(super) fn has_started(&self) -> bool {
        self.tools.values().any(|slot| match slot {
            ToolSlot::Started { .. } | ToolSlot::Ended { .. } => true,
            ToolSlot::Pending { .. } | ToolSlot::ServerRun { .. } => false,
        })
    }

    /// Ends every unfinished call of a complete reply, giving a unique id to one the endpoint
    /// sent without.
    ///
    /// # Errors
    /// Fails as an endpoint mismatch when a call has no name.
    pub(super) fn end_pending(&mut self, events: &mut Vec<StreamEvent>) -> Result<(), ModelError> {
        for (&index, slot) in &mut self.tools {
            slot.settle(self.step, index, events)?;
        }
        Ok(())
    }

    /// Ends the announced calls of an interrupted reply, leaving out those still waiting for
    /// their id or name.
    pub(super) fn end_started(&mut self, events: &mut Vec<StreamEvent>) {
        for slot in self.tools.values_mut() {
            slot.end(events);
        }
    }

    /// The slot of a fragment without an index: the call `id` names, or the latest unindexed
    /// call when the fragment has no id.
    fn unindexed_slot(&mut self, id: Option<&str>) -> Result<u32, ModelError> {
        let known = match id {
            Some(id) => self.tools.iter().find(|(_, slot)| slot.id() == id),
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

impl Default for ToolSlot {
    fn default() -> Self {
        Self::Pending {
            id: String::new(),
            name: String::new(),
            args: String::new(),
        }
    }
}

impl ToolSlot {
    fn id(&self) -> &str {
        match self {
            Self::Pending { id, .. }
            | Self::Started { id, .. }
            | Self::Ended { id }
            | Self::ServerRun { id } => id,
        }
    }

    /// Takes one fragment, announcing the call once both its id and its name are known.
    fn receive(
        &mut self,
        new_id: Option<String>,
        new_name: Option<String>,
        fragment: Option<String>,
        events: &mut Vec<StreamEvent>,
    ) {
        match self {
            Self::Pending { id, name, args } => {
                if let Some(new_id) = new_id {
                    *id = new_id;
                }
                if let Some(new_name) = new_name {
                    *name = new_name;
                }
                if let Some(fragment) = fragment {
                    args.push_str(&fragment);
                }
                if !id.is_empty() && !name.is_empty() {
                    *self = Self::start(mem::take(id), mem::take(name), mem::take(args), events);
                }
            }
            Self::Started { args, .. } => {
                if let Some(fragment) = fragment {
                    args.push_str(&fragment);
                    events.push(StreamEvent::ToolCallDelta { delta: fragment });
                }
            }
            Self::Ended { .. } | Self::ServerRun { .. } => {}
        }
    }

    fn start(id: String, name: String, args: String, events: &mut Vec<StreamEvent>) -> Self {
        events.push(StreamEvent::ToolCallStart {
            id: id.clone(),
            name: name.clone(),
        });
        if !args.is_empty() {
            events.push(StreamEvent::ToolCallDelta {
                delta: args.clone(),
            });
        }
        Self::Started { id, name, args }
    }

    fn settle(
        &mut self,
        step: u32,
        index: u32,
        events: &mut Vec<StreamEvent>,
    ) -> Result<(), ModelError> {
        if let Self::Pending { name, args, .. } = self {
            if name.is_empty() {
                return Err(error::endpoint_mismatch(
                    "tool call without a function name".to_owned(),
                ));
            }
            let short = &Uuid::new_v4().simple().to_string()[..8];
            let id = format!("call_{step}_{index}_{short}");
            *self = Self::start(id, mem::take(name), mem::take(args), events);
        }
        self.end(events);
        Ok(())
    }

    fn end(&mut self, events: &mut Vec<StreamEvent>) {
        if let Self::Started { id, name, args } = self {
            let id = mem::take(id);
            events.push(StreamEvent::ToolCallEnd {
                call: ToolCall::from_raw_arguments(id.clone(), mem::take(name), args, None),
            });
            *self = Self::Ended { id };
        }
    }
}

fn is_server_tool(name: Option<&str>) -> bool {
    matches!(name, Some("deepseek_web_search" | "deepseek_read_url"))
}
