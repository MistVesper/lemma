use std::collections::{HashMap, HashSet};
use std::iter;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use lemma_core::{ContentBlock, Message as CoreMessage, StopReason, ToolCall};
use uuid::Uuid;

use crate::branch_target::BranchTarget;
use crate::message::{ContextUpdate, Message as StoredMessage, MessageStatus};
use crate::session::Session;
use crate::session_error::SessionError;

/// The message tree of one session in memory, with the metadata its records describe.
#[derive(Debug)]
pub struct LoadedTree {
    meta: Session,
    messages: Vec<Arc<StoredMessage>>,
    index_by_id: HashMap<Uuid, usize>,
    children: HashMap<Option<Uuid>, Vec<usize>>,
}

impl LoadedTree {
    /// Builds the tree of `raw`, the messages of the session `meta` in append order.
    #[must_use]
    pub fn from_session(meta: Session, raw: Vec<StoredMessage>) -> Self {
        let mut messages = Vec::with_capacity(raw.len());
        let mut index_by_id = HashMap::with_capacity(raw.len());
        let mut children: HashMap<Option<Uuid>, Vec<usize>> = HashMap::new();
        for (idx, msg) in raw.into_iter().enumerate() {
            index_by_id.insert(msg.id, idx);
            children.entry(msg.parent_id).or_default().push(idx);
            messages.push(Arc::new(msg));
        }
        Self {
            meta,
            messages,
            index_by_id,
            children,
        }
    }

    /// The metadata of the session.
    #[must_use]
    pub fn meta(&self) -> &Session {
        &self.meta
    }

    /// Every message in append order.
    #[must_use]
    pub fn messages(&self) -> &[Arc<StoredMessage>] {
        &self.messages
    }

    /// The position of the message `id` in append order.
    #[must_use]
    pub fn index_of(&self, id: Uuid) -> Option<usize> {
        self.index_by_id.get(&id).copied()
    }

    /// The messages from the root to `leaf_id`.
    ///
    /// # Errors
    ///
    /// [`SessionError::Missing`] when a message on the way is absent.
    pub fn context_entries(&self, leaf_id: Uuid) -> Result<Vec<Arc<StoredMessage>>, SessionError> {
        let mut path = Vec::new();
        let mut current = Some(leaf_id);
        while let Some(id) = current {
            let Some(&idx) = self.index_by_id.get(&id) else {
                return Err(SessionError::Missing(format!("node {id} missing in tree")));
            };
            let entry = &self.messages[idx];
            path.push(Arc::clone(entry));
            current = entry.parent_id;
        }
        path.reverse();
        Ok(path)
    }

    /// The last context recorded on the way from the root to `leaf_id`.
    #[must_use]
    pub fn nearest_context_update(&self, leaf_id: Option<Uuid>) -> Option<&ContextUpdate> {
        let parent = |id: Option<Uuid>| id.and_then(|id| self.find(id));
        iter::successors(parent(leaf_id), |message| parent(message.parent_id))
            .find_map(|message| message.context_update.as_ref())
    }

    /// The message a user message sent to `target` follows, or `None` for a new root.
    ///
    /// # Errors
    ///
    /// [`SessionError::Missing`] when the active leaf is absent, and the error of
    /// [`validate_turn_boundary`](Self::validate_turn_boundary).
    pub fn resolve_branch_parent(
        &self,
        target: BranchTarget,
    ) -> Result<Option<Uuid>, SessionError> {
        match target {
            BranchTarget::ActiveLeaf => {
                if let Some(id) = self.meta.leaf_id {
                    if !self.index_by_id.contains_key(&id) {
                        return Err(SessionError::Missing(format!("node {id} missing in tree")));
                    }
                    self.validate_turn_boundary(id)?;
                }
                Ok(self.meta.leaf_id)
            }
            BranchTarget::Root => Ok(None),
            BranchTarget::Message(id) => {
                self.validate_turn_boundary(id)?;
                Ok(Some(id))
            }
        }
    }

    /// Checks that a turn can end at `target_id`, so that a user message can follow it.
    ///
    /// # Errors
    ///
    /// [`SessionError::MessageNotFound`] when the message is absent, and
    /// [`SessionError::InvalidBranchPoint`] for a user message or a step with an open tool call.
    pub fn validate_turn_boundary(&self, target_id: Uuid) -> Result<(), SessionError> {
        let Some(&idx) = self.index_by_id.get(&target_id) else {
            return Err(SessionError::MessageNotFound);
        };
        let entry = &self.messages[idx];
        if matches!(entry.body, CoreMessage::User { .. }) {
            return Err(SessionError::InvalidBranchPoint);
        }
        let has_tool_child = self.children.get(&Some(target_id)).is_some_and(|kids| {
            kids.iter().any(|&child_idx| {
                matches!(
                    self.messages[child_idx].body,
                    CoreMessage::ToolResult { .. }
                )
            })
        });
        if has_tool_child || !self.open_calls(entry).is_empty() {
            return Err(SessionError::InvalidBranchPoint);
        }
        Ok(())
    }

    /// Adds `message` and makes it the active leaf.
    pub fn push(&mut self, message: Arc<StoredMessage>) {
        self.meta.leaf_id = Some(message.id);
        self.meta.updated_at = message.created_at;
        let idx = self.messages.len();
        self.index_by_id.insert(message.id, idx);
        self.children
            .entry(message.parent_id)
            .or_default()
            .push(idx);
        self.messages.push(message);
    }

    /// Sets the label of the message at `index` in append order and returns the message.
    ///
    /// # Panics
    ///
    /// Panics when `index` is not one [`index_of`](Self::index_of) returned.
    pub fn apply_label(&mut self, index: usize, label: Option<String>) -> Arc<StoredMessage> {
        let message = Arc::make_mut(&mut self.messages[index]);
        message.label = label;
        Arc::clone(&self.messages[index])
    }

    /// Makes `leaf_id` the active leaf.
    pub fn apply_leaf(&mut self, leaf_id: Option<Uuid>, updated_at: DateTime<Utc>) {
        self.meta.leaf_id = leaf_id;
        self.meta.updated_at = updated_at;
    }

    /// Renames the session.
    pub fn apply_rename(&mut self, title: String) {
        self.meta.title = title;
    }

    /// Binds the session to `directories`.
    pub fn apply_directories(&mut self, directories: Vec<String>, updated_at: DateTime<Utc>) {
        self.meta.directories = directories;
        self.meta.updated_at = updated_at;
    }

    /// The message at the active leaf.
    #[must_use]
    pub fn active_leaf(&self) -> Option<&StoredMessage> {
        self.find(self.meta.leaf_id?)
    }

    /// Calls without a result of the step the active leaf belongs to.
    #[must_use]
    pub fn active_calls(&self) -> Vec<(u32, &ToolCall)> {
        self.active_leaf()
            .map_or_else(Vec::new, |leaf| self.open_calls(leaf))
    }

    /// Calls without a result of the step `leaf` belongs to, in call order, each with its
    /// index among the visible blocks of the step.
    #[must_use]
    pub fn open_calls(&self, leaf: &StoredMessage) -> Vec<(u32, &ToolCall)> {
        let (step, answered) = self.step_of(leaf);
        let mut calls = Vec::new();
        let mut visible_index = 0;
        for block in step
            .filter(|step| is_tool_step(step))
            .map_or(&[][..], |step| step.body.content())
        {
            if let ContentBlock::ToolCall(call) = block
                && !answered.contains(call.id.as_str())
            {
                calls.push((visible_index, call));
            }
            visible_index += u32::from(block.is_visible());
        }
        calls
    }

    /// Whether the turn at the active leaf still owes the reply that ends it. A leaf that
    /// something already follows was selected as a branch point and owes nothing.
    #[must_use]
    pub fn owes_reply(&self) -> bool {
        let Some(leaf) = self.active_leaf() else {
            return false;
        };
        if self.children.contains_key(&Some(leaf.id)) {
            return false;
        }
        match &leaf.body {
            CoreMessage::User { .. } => true,
            CoreMessage::Assistant { .. } => !self.open_calls(leaf).is_empty(),
            CoreMessage::ToolResult { .. } => self.step_of(leaf).0.is_some_and(is_tool_step),
        }
    }

    /// The message `leaf` follows once the tool results it ends are skipped, and the calls
    /// those results answer.
    fn step_of(&self, leaf: &StoredMessage) -> (Option<&StoredMessage>, HashSet<&str>) {
        let mut answered = HashSet::new();
        let mut cursor = self.find(leaf.id);
        while let Some(node) = cursor
            && let CoreMessage::ToolResult { tool_call_id, .. } = &node.body
        {
            answered.insert(tool_call_id.as_str());
            cursor = node.parent_id.and_then(|id| self.find(id));
        }
        (cursor, answered)
    }

    fn find(&self, id: Uuid) -> Option<&StoredMessage> {
        let &idx = self.index_by_id.get(&id)?;
        Some(self.messages[idx].as_ref())
    }
}

fn is_tool_step(message: &StoredMessage) -> bool {
    matches!(
        (&message.body, message.status),
        (
            CoreMessage::Assistant {
                stop_reason: StopReason::ToolUse,
                ..
            },
            MessageStatus::Done
        )
    )
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::DateTime;
    use lemma_core::{ContentBlock, Message as CoreMessage, StopReason, TextContent, ToolCall};
    use serde_json::json;
    use uuid::Uuid;

    use crate::message::{Message as StoredMessage, MessageStatus};
    use crate::session::Session;

    use super::{BranchTarget, LoadedTree, SessionError};

    fn make_session(leaf_id: Option<Uuid>) -> Session {
        Session {
            id: Uuid::new_v4(),
            title: "Original".to_owned(),
            leaf_id,
            directories: Vec::new(),
            updated_at: DateTime::UNIX_EPOCH,
        }
    }

    fn push_with_status(
        tree: &mut LoadedTree,
        parent_id: Option<Uuid>,
        body: CoreMessage,
        status: MessageStatus,
    ) -> Uuid {
        let id = Uuid::new_v4();
        tree.push(Arc::new(StoredMessage {
            id,
            parent_id,
            body,
            context_update: None,
            status,
            failure: None,
            provider_id: None,
            model: None,
            api_format: None,
            label: None,
            created_at: DateTime::UNIX_EPOCH,
        }));
        id
    }

    fn push(tree: &mut LoadedTree, parent_id: Option<Uuid>, body: CoreMessage) -> Uuid {
        push_with_status(tree, parent_id, body, MessageStatus::Done)
    }

    fn user(text: &str) -> CoreMessage {
        CoreMessage::User {
            content: vec![ContentBlock::Text(TextContent {
                text: text.to_owned(),
            })],
            context_update: None,
        }
    }

    fn calls(names: &[(&str, &str)]) -> CoreMessage {
        CoreMessage::Assistant {
            content: names
                .iter()
                .map(|(id, name)| {
                    ContentBlock::ToolCall(ToolCall::from_value(*id, *name, json!({}), None))
                })
                .collect(),
            stop_reason: StopReason::ToolUse,
            usage: None,
        }
    }

    fn tool_result(call_id: &str, name: &str) -> CoreMessage {
        CoreMessage::ToolResult {
            tool_call_id: call_id.to_owned(),
            tool_name: name.to_owned(),
            content: Vec::new(),
            is_error: false,
            details: None,
            started_at: None,
            finished_at: None,
        }
    }

    #[test]
    fn partially_answered_steps_stay_open_and_aborted_steps_close_the_turn() {
        let mut tree = LoadedTree::from_session(make_session(None), Vec::new());
        let prompt = push(&mut tree, None, user("run tools"));
        let step = push(
            &mut tree,
            Some(prompt),
            calls(&[("c1", "read_file"), ("c2", "write_file")]),
        );
        let first = push(&mut tree, Some(step), tool_result("c1", "read_file"));
        for open in [step, first] {
            assert!(
                matches!(
                    tree.validate_turn_boundary(open),
                    Err(SessionError::InvalidBranchPoint)
                ),
                "a step with an unanswered call is no branch point"
            );
        }

        let second = push(&mut tree, Some(first), tool_result("c2", "write_file"));
        assert!(
            tree.validate_turn_boundary(second).is_ok(),
            "the last result of a step is a branch point"
        );

        let aborted = push_with_status(
            &mut tree,
            Some(second),
            calls(&[("c3", "shell")]),
            MessageStatus::Aborted,
        );
        assert!(
            tree.active_calls().is_empty(),
            "an aborted step leaves no call to answer"
        );
        assert!(!tree.owes_reply(), "an aborted step ends the turn");
        assert!(tree.validate_turn_boundary(aborted).is_ok());
    }

    #[test]
    fn loaded_tree_covers_missing_leaf_boundaries_rename_and_orphan_tool_results() {
        let empty = LoadedTree::from_session(make_session(None), Vec::new());
        assert!(matches!(
            empty.resolve_branch_parent(BranchTarget::ActiveLeaf),
            Ok(None)
        ));
        assert!(matches!(
            empty.resolve_branch_parent(BranchTarget::Root),
            Ok(None)
        ));
        assert!(matches!(
            empty.validate_turn_boundary(Uuid::new_v4()),
            Err(SessionError::MessageNotFound)
        ));

        let missing_leaf = Uuid::new_v4();
        let mut tree = LoadedTree::from_session(make_session(Some(missing_leaf)), Vec::new());
        assert!(matches!(
            tree.resolve_branch_parent(BranchTarget::ActiveLeaf),
            Err(SessionError::Missing(_))
        ));
        assert!(!tree.owes_reply(), "a missing leaf owes nothing");

        tree.apply_rename("Renamed".to_owned());
        assert_eq!(tree.meta.title, "Renamed");

        let prompt = push(&mut tree, None, user("hi"));
        assert!(matches!(
            tree.validate_turn_boundary(prompt),
            Err(SessionError::InvalidBranchPoint)
        ));
        assert!(matches!(
            tree.resolve_branch_parent(BranchTarget::ActiveLeaf),
            Err(SessionError::InvalidBranchPoint)
        ));
        assert!(matches!(
            tree.resolve_branch_parent(BranchTarget::Message(prompt)),
            Err(SessionError::InvalidBranchPoint)
        ));

        let step = push(&mut tree, Some(prompt), calls(&[("c1", "shell")]));
        assert!(matches!(
            tree.validate_turn_boundary(step),
            Err(SessionError::InvalidBranchPoint)
        ));

        let reply = push(
            &mut tree,
            Some(prompt),
            CoreMessage::Assistant {
                content: vec![ContentBlock::Text(TextContent {
                    text: "done".to_owned(),
                })],
                stop_reason: StopReason::Stop,
                usage: None,
            },
        );
        assert_eq!(
            tree.resolve_branch_parent(BranchTarget::ActiveLeaf).ok(),
            Some(Some(reply))
        );
        assert_eq!(
            tree.resolve_branch_parent(BranchTarget::Message(reply))
                .ok(),
            Some(Some(reply))
        );

        tree.apply_leaf(Some(prompt), DateTime::UNIX_EPOCH);
        assert!(!tree.owes_reply(), "an answered input owes nothing");

        let tool_under_user = push(&mut tree, Some(prompt), tool_result("c1", "shell"));
        assert!(!tree.owes_reply(), "a result without a step owes nothing");
        assert!(tree.validate_turn_boundary(tool_under_user).is_ok());

        let orphan_tool = push(&mut tree, None, tool_result("c2", "shell"));
        assert!(tree.validate_turn_boundary(orphan_tool).is_ok());
    }
}
