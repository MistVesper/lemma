use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use lemma_core::{ContentBlock, Message as CoreMessage, StopReason};
use lemma_store::session::{
    BranchTarget, Message as StoredMessage, MessageStatus, Session, SessionError,
    UnclosedTurnAction,
};
use uuid::Uuid;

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
        let mut approx_bytes = 256;
        for (idx, msg) in raw.into_iter().enumerate() {
            approx_bytes += estimate_message_bytes(&msg);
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
        self.approx_bytes += estimate_message_bytes(&msg);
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
        message_id: Uuid,
        label: Option<String>,
        updated_at: DateTime<Utc>,
    ) -> Option<Arc<StoredMessage>> {
        let &idx = self.index_by_id.get(&message_id)?;
        Arc::make_mut(&mut self.messages[idx]).label = label;
        self.meta.updated_at = updated_at;
        Some(Arc::clone(&self.messages[idx]))
    }

    pub(crate) fn apply_leaf(&mut self, leaf_id: Option<Uuid>, updated_at: DateTime<Utc>) {
        self.meta.leaf_id = leaf_id;
        self.meta.updated_at = updated_at;
    }

    pub(crate) fn apply_rename(&mut self, title: String, updated_at: DateTime<Utc>) {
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

fn estimate_message_bytes(msg: &StoredMessage) -> usize {
    let content_bytes: usize = msg
        .body
        .content()
        .iter()
        .map(|block| match block {
            ContentBlock::Text(t) => t.text.len() + 32,
            ContentBlock::Thinking(t) => t.thinking.len() + 96,
            ContentBlock::ToolCall(c) => c.id.len() + c.name.len() + 128,
            ContentBlock::WebSearch(w) => w.query.len() + w.sources.len() * 128 + 64,
        })
        .sum();
    256 + content_bytes
}
