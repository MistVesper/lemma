use std::collections::HashMap;
use std::iter;

use uuid::Uuid;

use crate::model::Message as CoreMessage;
use crate::session::{Message, MessageStatus, SessionError};

/// The bodies on the path from the root to `leaf_id`, root first.
pub fn build_context_path(entries: &[Message], leaf_id: Uuid) -> Result<Vec<CoreMessage>, SessionError> {
    let tree = Tree::new(entries);
    let mut path =
        tree.ancestry(Some(leaf_id)).map(|entry| entry.map(|m| m.body.clone())).collect::<Result<Vec<_>, _>>()?;
    path.reverse();
    Ok(path)
}

/// The messages of one session by id.
pub(super) struct Tree<'entries>(HashMap<Uuid, &'entries Message>);

impl<'entries> Tree<'entries> {
    pub(super) fn new(entries: &'entries [Message]) -> Self {
        Self(entries.iter().map(|m| (m.id, m)).collect())
    }

    pub(super) fn get(&self, id: Uuid) -> Result<&'entries Message, SessionError> {
        self.0.get(&id).copied().ok_or_else(|| SessionError::Missing(format!("node {id} missing in tree")))
    }

    /// `start` and its ancestors; an absent message ends the walk with its error.
    pub(super) fn ancestry(
        &self,
        start: Option<Uuid>,
    ) -> impl Iterator<Item = Result<&'entries Message, SessionError>> {
        iter::successors(start.map(|id| self.get(id)), |entry| entry.as_ref().ok()?.parent_id.map(|id| self.get(id)))
    }

    /// A turn continues from a settled assistant message or tool result, unless a tool result hangs
    /// below it: continuing there would split a tool round.
    pub(super) fn check_turn_boundary(&self, id: Uuid) -> Result<(), SessionError> {
        let target = self.0.get(&id).ok_or(SessionError::MessageNotFound)?;
        let is_tool_result = |m: &Message| matches!(m.body, CoreMessage::ToolResult { .. });
        let splits_tool_round = self.0.values().any(|m| m.parent_id == Some(id) && is_tool_result(m));
        let settled_reply =
            target.status != MessageStatus::Streaming && !matches!(target.body, CoreMessage::User { .. });
        if !settled_reply || splits_tool_round {
            return Err(SessionError::InvalidBranchPoint);
        }
        Ok(())
    }
}
