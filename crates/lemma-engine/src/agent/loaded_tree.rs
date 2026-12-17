use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use lemma_core::{ContentBlock, Message as CoreMessage, StopReason};
use lemma_store::session::{Message as StoredMessage, MessageStatus, Session, SessionError};
use uuid::Uuid;

use crate::agent::branch_target::BranchTarget;

/// Estimated bytes of one tree beyond its messages: the session row plus empty indexes.
const TREE_OVERHEAD_BYTES: usize = 256;

/// Estimated bytes each message adds outside [`StoredMessage::approx_bytes`]: its `Arc`
/// header plus its `index_by_id` and `children` entries.
const INDEX_BYTES_PER_MESSAGE: usize = 64;

/// Synthetic record needed to close a turn left open at the active leaf.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum UnclosedTurnAction {
    /// Append an empty `status = Aborted` assistant message under a bare user leaf.
    AbortedAssistant { parent_id: Uuid },
    /// Append an error `ToolResult` for an unanswered `ToolCall` on the active assistant step.
    CancelledToolResult {
        tool_call_id: String,
        tool_name: String,
    },
}

#[derive(Debug)]
pub(crate) struct LoadedTree {
    pub(crate) meta: Session,
    pub(crate) messages: Vec<Arc<StoredMessage>>,
    pub(crate) index_by_id: HashMap<Uuid, usize>,
    pub(crate) children: HashMap<Option<Uuid>, Vec<usize>>,
    pub(crate) approx_bytes: usize,
}

impl LoadedTree {
    pub(crate) fn from_session(meta: Session, raw: Vec<StoredMessage>) -> Self {
        let mut messages = Vec::with_capacity(raw.len());
        let mut index_by_id = HashMap::with_capacity(raw.len());
        let mut children: HashMap<Option<Uuid>, Vec<usize>> = HashMap::new();
        let mut approx_bytes = TREE_OVERHEAD_BYTES + meta.title.len();
        for (idx, msg) in raw.into_iter().enumerate() {
            approx_bytes += resident_message_bytes(&msg);
            index_by_id.insert(msg.id, idx);
            children.entry(msg.parent_id).or_default().push(idx);
            messages.push(Arc::new(msg));
        }
        Self {
            meta,
            messages,
            index_by_id,
            children,
            approx_bytes,
        }
    }

    pub(crate) fn context_entries(
        &self,
        leaf_id: Uuid,
    ) -> Result<Vec<Arc<StoredMessage>>, SessionError> {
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

    pub(crate) fn resolve_branch_parent(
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

    pub(crate) fn validate_turn_boundary(&self, target_id: Uuid) -> Result<(), SessionError> {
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
        if has_tool_child || !self.unanswered_tool_calls_from(entry).is_empty() {
            return Err(SessionError::InvalidBranchPoint);
        }
        Ok(())
    }

    pub(crate) fn unclosed_actions(&self) -> Vec<UnclosedTurnAction> {
        let Some(lid) = self.meta.leaf_id else {
            return Vec::new();
        };
        let Some(&idx) = self.index_by_id.get(&lid) else {
            return Vec::new();
        };
        let leaf = &self.messages[idx];
        if matches!(leaf.body, CoreMessage::User { .. }) {
            let has_child = self
                .children
                .get(&Some(lid))
                .is_some_and(|kids| !kids.is_empty());
            return if has_child {
                Vec::new()
            } else {
                vec![UnclosedTurnAction::AbortedAssistant { parent_id: lid }]
            };
        }
        self.unanswered_tool_calls_from(leaf)
            .into_iter()
            .map(
                |(tool_call_id, tool_name)| UnclosedTurnAction::CancelledToolResult {
                    tool_call_id,
                    tool_name,
                },
            )
            .collect()
    }

    pub(crate) fn push_message(&mut self, msg: StoredMessage) -> Arc<StoredMessage> {
        self.approx_bytes += resident_message_bytes(&msg);
        self.meta.leaf_id = Some(msg.id);
        self.meta.updated_at = msg.created_at;
        let idx = self.messages.len();
        self.index_by_id.insert(msg.id, idx);
        self.children.entry(msg.parent_id).or_default().push(idx);
        let shared = Arc::new(msg);
        self.messages.push(Arc::clone(&shared));
        shared
    }

    pub(crate) fn apply_label(
        &mut self,
        index: usize,
        label: Option<String>,
        updated_at: DateTime<Utc>,
    ) -> Arc<StoredMessage> {
        let message = Arc::make_mut(&mut self.messages[index]);
        let before = message.approx_bytes();
        message.label = label;
        self.approx_bytes = self.approx_bytes - before + message.approx_bytes();
        self.meta.updated_at = updated_at;
        Arc::clone(&self.messages[index])
    }

    pub(crate) fn apply_leaf(&mut self, leaf_id: Option<Uuid>, updated_at: DateTime<Utc>) {
        self.meta.leaf_id = leaf_id;
        self.meta.updated_at = updated_at;
    }

    pub(crate) fn apply_rename(&mut self, title: String, updated_at: DateTime<Utc>) {
        self.approx_bytes = self.approx_bytes - self.meta.title.len() + title.len();
        self.meta.title = title;
        self.meta.updated_at = updated_at;
    }

    fn unanswered_tool_calls_from(&self, start: &StoredMessage) -> Vec<(String, String)> {
        let mut answered = HashSet::new();
        let mut cursor = Some(start);
        while let Some(node) = cursor {
            match &node.body {
                CoreMessage::ToolResult { tool_call_id, .. } => {
                    answered.insert(tool_call_id.as_str());
                    cursor = node
                        .parent_id
                        .and_then(|pid| self.index_by_id.get(&pid))
                        .map(|&idx| self.messages[idx].as_ref());
                }
                CoreMessage::Assistant {
                    content,
                    stop_reason,
                    ..
                } => {
                    if node.status != MessageStatus::Done || *stop_reason != StopReason::ToolUse {
                        return Vec::new();
                    }
                    return content
                        .iter()
                        .filter_map(|block| match block {
                            ContentBlock::ToolCall(call)
                                if !answered.contains(call.id.as_str()) =>
                            {
                                Some((call.id.clone(), call.name.clone()))
                            }
                            _ => None,
                        })
                        .collect();
                }
                CoreMessage::User { .. } => return Vec::new(),
            }
        }
        Vec::new()
    }
}

fn resident_message_bytes(msg: &StoredMessage) -> usize {
    msg.approx_bytes() + INDEX_BYTES_PER_MESSAGE
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use lemma_core::{ContentBlock, Message as CoreMessage, StopReason, TextContent, ToolCall};
    use lemma_store::session::{Message as StoredMessage, MessageStatus, Session};
    use serde_json::Map;
    use uuid::Uuid;

    use super::{BranchTarget, LoadedTree, SessionError, UnclosedTurnAction};

    fn make_session(leaf_id: Option<Uuid>) -> Session {
        let now = Utc::now();
        Session {
            id: Uuid::new_v4(),
            title: "Original".to_owned(),
            leaf_id,
            directory: None,
            created_at: now,
            updated_at: now,
        }
    }

    fn make_msg(session_id: Uuid, parent_id: Option<Uuid>, body: CoreMessage) -> StoredMessage {
        StoredMessage {
            id: Uuid::new_v4(),
            session_id,
            parent_id,
            body,
            status: MessageStatus::Done,
            error: None,
            provider_id: None,
            model: None,
            api_format: None,
            label: None,
            created_at: Utc::now(),
        }
    }

    fn calls(names: &[(&str, &str)]) -> CoreMessage {
        CoreMessage::Assistant {
            content: names
                .iter()
                .map(|(id, name)| ContentBlock::ToolCall(ToolCall::new(*id, *name, Map::new())))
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
        let sid = tree.meta.id;
        let user = tree.push_message(make_msg(
            sid,
            None,
            CoreMessage::User {
                content: vec![ContentBlock::Text(TextContent {
                    text: "run tools".to_owned(),
                })],
            },
        ));
        let step = tree.push_message(make_msg(
            sid,
            Some(user.id),
            calls(&[("c1", "read_file"), ("c2", "write_file")]),
        ));
        let first = tree.push_message(make_msg(sid, Some(step.id), tool_result("c1", "read_file")));
        assert_eq!(
            tree.unclosed_actions(),
            vec![UnclosedTurnAction::CancelledToolResult {
                tool_call_id: "c2".to_owned(),
                tool_name: "write_file".to_owned(),
            }],
            "only the unanswered call is cancelled"
        );
        for open in [step.id, first.id] {
            assert!(matches!(
                tree.validate_turn_boundary(open),
                Err(SessionError::InvalidBranchPoint)
            ));
        }

        let second = tree.push_message(make_msg(
            sid,
            Some(first.id),
            tool_result("c2", "write_file"),
        ));
        assert!(tree.unclosed_actions().is_empty());
        assert!(tree.validate_turn_boundary(second.id).is_ok());

        let mut aborted = make_msg(sid, Some(second.id), calls(&[("c3", "bash")]));
        aborted.status = MessageStatus::Aborted;
        let aborted = tree.push_message(aborted);
        assert!(
            tree.unclosed_actions().is_empty(),
            "an aborted step leaves no call to answer"
        );
        assert!(tree.validate_turn_boundary(aborted.id).is_ok());
    }

    #[test]
    fn loaded_tree_covers_missing_leaf_boundaries_rename_and_orphan_tool_results() {
        let empty = LoadedTree::from_session(make_session(None), Vec::new());
        assert!(empty.unclosed_actions().is_empty());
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
        assert!(tree.unclosed_actions().is_empty());

        let now = Utc::now();
        tree.apply_rename("Renamed".to_owned(), now);
        assert_eq!(tree.meta.title, "Renamed");

        let sid = tree.meta.id;
        let user = tree.push_message(make_msg(
            sid,
            None,
            CoreMessage::User {
                content: vec![ContentBlock::Text(TextContent {
                    text: "hi".to_owned(),
                })],
            },
        ));
        assert_eq!(
            tree.unclosed_actions().len(),
            1,
            "user leaf without child needs synthetic abort"
        );
        assert!(matches!(
            tree.validate_turn_boundary(user.id),
            Err(SessionError::InvalidBranchPoint)
        ));
        assert!(matches!(
            tree.resolve_branch_parent(BranchTarget::ActiveLeaf),
            Err(SessionError::InvalidBranchPoint)
        ));
        assert!(matches!(
            tree.resolve_branch_parent(BranchTarget::Message(user.id)),
            Err(SessionError::InvalidBranchPoint)
        ));

        let assistant = tree.push_message(make_msg(
            sid,
            Some(user.id),
            CoreMessage::Assistant {
                content: vec![ContentBlock::ToolCall(ToolCall::new(
                    "c1",
                    "bash",
                    Map::new(),
                ))],
                stop_reason: StopReason::ToolUse,
                usage: None,
            },
        ));
        assert!(matches!(
            tree.validate_turn_boundary(assistant.id),
            Err(SessionError::InvalidBranchPoint)
        ));
        assert_eq!(tree.unclosed_actions().len(), 1);

        let plain_assistant = tree.push_message(make_msg(
            sid,
            Some(user.id),
            CoreMessage::Assistant {
                content: vec![ContentBlock::Text(TextContent {
                    text: "done".to_owned(),
                })],
                stop_reason: StopReason::Stop,
                usage: None,
            },
        ));
        assert_eq!(
            tree.resolve_branch_parent(BranchTarget::ActiveLeaf).ok(),
            Some(Some(plain_assistant.id))
        );
        assert_eq!(
            tree.resolve_branch_parent(BranchTarget::Message(plain_assistant.id))
                .ok(),
            Some(Some(plain_assistant.id))
        );
        assert!(tree.unclosed_actions().is_empty());

        tree.apply_leaf(Some(user.id), now);
        assert!(
            tree.unclosed_actions().is_empty(),
            "user leaf with child needs no synthetic abort"
        );

        let tool_under_user = tree.push_message(make_msg(
            sid,
            Some(user.id),
            CoreMessage::ToolResult {
                tool_call_id: "c1".to_owned(),
                tool_name: "bash".to_owned(),
                content: Vec::new(),
                is_error: false,
                details: None,
                started_at: None,
                finished_at: None,
            },
        ));
        assert!(tree.unclosed_actions().is_empty());
        assert!(tree.validate_turn_boundary(tool_under_user.id).is_ok());

        let orphan_tool = tree.push_message(make_msg(
            sid,
            None,
            CoreMessage::ToolResult {
                tool_call_id: "c2".to_owned(),
                tool_name: "bash".to_owned(),
                content: Vec::new(),
                is_error: false,
                details: None,
                started_at: None,
                finished_at: None,
            },
        ));
        assert!(tree.validate_turn_boundary(orphan_tool.id).is_ok());
    }
}
