use std::collections::HashMap;

use lemma_core::Usage;
use lemma_core::wire::{Message, MessageRole, ToolResult};

use crate::block_text;

/// The settled messages of a session in arrival order and the path to its active leaf.
///
/// Messages are addressed by their position, which stays valid until [`Self::replace`]. Only a
/// message's label changes after it settled.
#[derive(Debug, Default)]
pub(crate) struct MessageTree {
    messages: Vec<Message>,
    positions: HashMap<String, usize>,
    parents: Vec<Option<usize>>,
    is_parent: Vec<bool>,
    path: Vec<usize>,
    path_count: i32,
    total_usage: Option<Usage>,
    revision: i32,
}

impl MessageTree {
    /// Replaces every message, making `leaf_id` the active leaf.
    pub(crate) fn replace(&mut self, messages: Vec<Message>, leaf_id: Option<&str>) {
        self.messages.clear();
        self.positions.clear();
        self.parents.clear();
        self.is_parent.clear();
        self.path_count = 0;
        self.total_usage = None;
        for message in messages {
            self.insert(message);
        }
        self.path = self.path_to(leaf_id.and_then(|id| self.find(id)));
        self.revision += 1;
    }

    /// Makes `message` the active leaf, adding it unless its id is known.
    pub(crate) fn settle(&mut self, message: Message) {
        let leaf = match self.find(&message.id) {
            Some(known) => known,
            None => self.insert(message),
        };
        self.move_leaf(Some(leaf));
    }

    /// Makes the message `leaf_id` the active leaf; the path is empty without a known one.
    pub(crate) fn select(&mut self, leaf_id: Option<&str>) {
        self.move_leaf(leaf_id.and_then(|id| self.find(id)));
    }

    pub(crate) fn set_label(&mut self, message_id: &str, label: Option<String>) {
        if let Some(position) = self.find(message_id) {
            self.messages[position].label = label;
            self.revision += 1;
        }
    }

    pub(crate) fn find(&self, message_id: &str) -> Option<usize> {
        self.positions.get(message_id).copied()
    }

    pub(crate) fn message(&self, position: usize) -> &Message {
        &self.messages[position]
    }

    pub(crate) fn len(&self) -> usize {
        self.messages.len()
    }

    /// Parent of the message at `position`; a message whose parent is missing is a root.
    pub(crate) fn parent(&self, position: usize) -> Option<usize> {
        self.parents[position]
    }

    /// Positions from the root to the active leaf.
    pub(crate) fn path(&self) -> &[usize] {
        &self.path
    }

    pub(crate) fn leaf_id(&self) -> Option<&str> {
        self.path.last().map(|&leaf| self.message(leaf).id.as_str())
    }

    /// Text and parent id of the question `question_id`; `None` when no user message has the id.
    pub(crate) fn question(&self, question_id: &str) -> Option<(String, Option<String>)> {
        let message = self.message(self.find(question_id)?);
        (message.role == MessageRole::User).then(|| {
            (
                block_text::message_text(&message.blocks),
                message.parent_id.clone(),
            )
        })
    }

    /// The result of tool call `call_id` among `following`, the positions after its message on
    /// a path; later replies may reuse the id.
    pub(crate) fn call_result(
        &self,
        following: &[usize],
        call_id: &str,
    ) -> Option<(&Message, &ToolResult)> {
        following
            .iter()
            .map(|&position| self.message(position))
            .take_while(|message| message.role != MessageRole::Assistant)
            .find_map(|message| {
                let result = message.tool_result.as_ref()?;
                (result.tool_call_id == call_id).then_some((message, result))
            })
    }

    /// Whether a result of tool call `call_id` directly follows the active leaf.
    pub(crate) fn leaf_has_result(&self, call_id: &str) -> bool {
        let leaf = self.path.last().copied();
        self.messages
            .iter()
            .zip(&self.parents)
            .any(|(message, &parent)| {
                parent == leaf
                    && message
                        .tool_result
                        .as_ref()
                        .is_some_and(|result| result.tool_call_id == call_id)
            })
    }

    /// Number of messages without children.
    pub(crate) fn path_count(&self) -> i32 {
        self.path_count
    }

    /// Tokens of every reply on any path; `None` while no reply reported any.
    pub(crate) fn total_usage(&self) -> Option<Usage> {
        self.total_usage
    }

    /// Grows with every change of the messages, their labels, or the active leaf.
    pub(crate) fn revision(&self) -> i32 {
        self.revision
    }

    fn insert(&mut self, message: Message) -> usize {
        let position = self.messages.len();
        let parent = message.parent_id.as_deref().and_then(|id| self.find(id));
        let extends_a_path = parent.is_some_and(|parent| !self.is_parent[parent]);
        if let Some(parent) = parent {
            self.is_parent[parent] = true;
        }
        if !extends_a_path {
            self.path_count += 1;
        }
        self.total_usage = Usage::sum(self.total_usage.into_iter().chain(message.usage));
        self.positions.insert(message.id.clone(), position);
        self.parents.push(parent);
        self.is_parent.push(false);
        self.messages.push(message);
        self.revision += 1;
        position
    }

    fn move_leaf(&mut self, leaf: Option<usize>) {
        let current = self.path.last().copied();
        if leaf == current {
            return;
        }
        match leaf {
            Some(next) if current.is_some() && self.parents[next] == current => {
                self.path.push(next);
            }
            _ => self.path = self.path_to(leaf),
        }
        self.revision += 1;
    }

    fn path_to(&self, leaf: Option<usize>) -> Vec<usize> {
        let mut path = Vec::new();
        let mut next = leaf;
        while let Some(position) = next {
            path.push(position);
            next = self.parents[position];
        }
        path.reverse();
        path
    }
}
