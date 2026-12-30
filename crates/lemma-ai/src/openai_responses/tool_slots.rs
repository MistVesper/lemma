#![deny(clippy::wildcard_enum_match_arm)]

use std::collections::BTreeMap;
use std::mem;

use lemma_core::{ToolCall, ToolCallReplay};

use crate::error;
use crate::model_error::ModelError;
use crate::stream_event::StreamEvent;

use super::event::OutputItem;

const UNINDEXED_BASE: u32 = 1 << 30;

/// The function calls of one response, assembled from their streamed items and deltas.
pub(super) struct ToolSlots {
    next_unindexed: u32,
    tools: BTreeMap<u32, ToolSlot>,
}

/// One function call of the response.
enum ToolSlot {
    /// Waits for a call id and a name, keeping the arguments that arrived before them.
    Pending {
        item_id: String,
        call_id: String,
        name: String,
        args: String,
    },
    /// Announced to the reader and still receiving arguments.
    Started {
        item_id: String,
        call_id: String,
        name: String,
        args: String,
    },
    /// Reported in full; `item_id` still claims late events without an output index.
    Ended { item_id: String },
}

impl Default for ToolSlots {
    fn default() -> Self {
        Self {
            next_unindexed: UNINDEXED_BASE,
            tools: BTreeMap::new(),
        }
    }
}

impl ToolSlots {
    pub(super) fn has_started(&self) -> bool {
        self.tools.values().any(|slot| match slot {
            ToolSlot::Started { .. } | ToolSlot::Ended { .. } => true,
            ToolSlot::Pending { .. } => false,
        })
    }

    pub(super) fn item_added(
        &mut self,
        output_index: Option<u32>,
        item: OutputItem,
    ) -> Result<Vec<StreamEvent>, ModelError> {
        let slot = self.slot(output_index, item.id.as_deref())?;
        slot.identify(item.id, item.call_id, item.name);
        let mut events = Vec::new();
        slot.append(item.arguments.unwrap_or_default(), &mut events);
        Ok(events)
    }

    /// Ends the call of `item`, whose `arguments` replace the fragments received before.
    ///
    /// # Errors
    /// Fails as an endpoint mismatch when the call has no call id or no name.
    pub(super) fn item_done(
        &mut self,
        output_index: Option<u32>,
        item: OutputItem,
    ) -> Result<Vec<StreamEvent>, ModelError> {
        let slot = self.slot(output_index, item.id.as_deref())?;
        slot.identify(item.id, item.call_id, item.name);
        if let Some(arguments) = item.arguments.filter(|args| !args.is_empty()) {
            slot.replace_args(arguments);
        }
        let mut events = Vec::new();
        slot.settle(&mut events)?;
        Ok(events)
    }

    pub(super) fn delta(
        &mut self,
        output_index: Option<u32>,
        item_id: Option<&str>,
        fragment: String,
    ) -> Result<Vec<StreamEvent>, ModelError> {
        let slot = self.slot(output_index, item_id)?;
        let mut events = Vec::new();
        slot.append(fragment, &mut events);
        Ok(events)
    }

    /// Ends every unfinished call of a complete response.
    ///
    /// # Errors
    /// Fails as an endpoint mismatch when a call has no call id or no name.
    pub(super) fn end_pending(&mut self, events: &mut Vec<StreamEvent>) -> Result<(), ModelError> {
        for slot in self.tools.values_mut() {
            slot.settle(events)?;
        }
        Ok(())
    }

    /// Ends the announced calls of an interrupted response, leaving out those still waiting for
    /// their call id or name.
    pub(super) fn end_started(&mut self, events: &mut Vec<StreamEvent>) {
        for slot in self.tools.values_mut() {
            slot.end(events);
        }
    }

    fn slot(
        &mut self,
        output_index: Option<u32>,
        item_id: Option<&str>,
    ) -> Result<&mut ToolSlot, ModelError> {
        let key = if let Some(index) = output_index {
            index
        } else if let Some(id) = item_id.filter(|s| !s.is_empty())
            && let Some((&found, _)) = self.tools.iter().find(|(_, slot)| slot.item_id() == id)
        {
            found
        } else {
            let allocated = self.next_unindexed;
            self.next_unindexed = allocated.checked_add(1).ok_or_else(|| {
                error::endpoint_mismatch("unindexed tool calls overflow u32".to_owned())
            })?;
            allocated
        };
        Ok(self.tools.entry(key).or_default())
    }
}

impl Default for ToolSlot {
    fn default() -> Self {
        Self::Pending {
            item_id: String::new(),
            call_id: String::new(),
            name: String::new(),
            args: String::new(),
        }
    }
}

impl ToolSlot {
    fn item_id(&self) -> &str {
        match self {
            Self::Pending { item_id, .. }
            | Self::Started { item_id, .. }
            | Self::Ended { item_id } => item_id,
        }
    }

    /// Records the identity an item carries; the call id and the name of an announced call stay
    /// as announced.
    fn identify(
        &mut self,
        new_item_id: Option<String>,
        new_call_id: Option<String>,
        new_name: Option<String>,
    ) {
        match self {
            Self::Pending {
                item_id,
                call_id,
                name,
                ..
            } => {
                overwrite(item_id, new_item_id);
                overwrite(call_id, new_call_id);
                overwrite(name, new_name);
            }
            Self::Started { item_id, .. } | Self::Ended { item_id } => {
                overwrite(item_id, new_item_id);
            }
        }
    }

    /// Appends one fragment, announcing the call once both its call id and its name are known.
    fn append(&mut self, fragment: String, events: &mut Vec<StreamEvent>) {
        match self {
            Self::Pending { args, .. } => {
                args.push_str(&fragment);
                self.start(events);
            }
            Self::Started { args, .. } => {
                if !fragment.is_empty() {
                    args.push_str(&fragment);
                    events.push(StreamEvent::ToolCallDelta { delta: fragment });
                }
            }
            Self::Ended { .. } => {}
        }
    }

    fn replace_args(&mut self, arguments: String) {
        match self {
            Self::Pending { args, .. } | Self::Started { args, .. } => *args = arguments,
            Self::Ended { .. } => {}
        }
    }

    fn start(&mut self, events: &mut Vec<StreamEvent>) {
        let Self::Pending {
            item_id,
            call_id,
            name,
            args,
        } = self
        else {
            return;
        };
        if call_id.is_empty() || name.is_empty() {
            return;
        }
        events.push(StreamEvent::ToolCallStart {
            id: call_id.clone(),
            name: name.clone(),
        });
        if !args.is_empty() {
            events.push(StreamEvent::ToolCallDelta {
                delta: args.clone(),
            });
        }
        *self = Self::Started {
            item_id: mem::take(item_id),
            call_id: mem::take(call_id),
            name: mem::take(name),
            args: mem::take(args),
        };
    }

    fn settle(&mut self, events: &mut Vec<StreamEvent>) -> Result<(), ModelError> {
        self.start(events);
        if let Self::Pending { name, .. } = self {
            let missing = if name.is_empty() { "name" } else { "call_id" };
            return Err(error::endpoint_mismatch(format!(
                "function call without a {missing}"
            )));
        }
        self.end(events);
        Ok(())
    }

    fn end(&mut self, events: &mut Vec<StreamEvent>) {
        if let Self::Started {
            item_id,
            call_id,
            name,
            args,
        } = self
        {
            let item_id = mem::take(item_id);
            let replay = (!item_id.is_empty()).then(|| ToolCallReplay::OpenAiResponses {
                item_id: item_id.clone(),
            });
            events.push(StreamEvent::ToolCallEnd {
                call: ToolCall::from_raw_arguments(
                    mem::take(call_id),
                    mem::take(name),
                    args,
                    replay,
                ),
            });
            *self = Self::Ended { item_id };
        }
    }
}

fn overwrite(value: &mut String, new: Option<String>) {
    if let Some(new) = new.filter(|new| !new.is_empty()) {
        *value = new;
    }
}
