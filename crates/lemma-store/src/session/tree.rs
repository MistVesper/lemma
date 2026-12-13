use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use lemma_core::{ContentBlock, Message as CoreMessage, StopReason};

use crate::session::message::{Message, MessageStatus};
use crate::session::session_error::SessionError;

/// Synthetic node needed to close an interrupted open turn at `leaf_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnclosedTurnAction {
    /// Append an empty `status = Aborted` assistant message under a bare user leaf.
    AbortedAssistant {
        /// User message ID to attach under.
        parent_id: Uuid,
    },
    /// Append an error `ToolResult` for an unanswered `ToolCall` on the active assistant step.
    CancelledToolResult {
        /// Tool call ID declared by the assistant.
        tool_call_id: String,
        /// Tool wire name declared by the assistant.
        tool_name: String,
    },
}

/// Follows parent pointers from `leaf_id` to the root and returns the canonical
/// messages on that path, root first.
///
/// # Errors
///
/// [`SessionError::Missing`] when a message on the path is absent from `entries`.
pub fn build_context_path(
    entries: &[Message],
    leaf_id: Uuid,
) -> Result<Vec<CoreMessage>, SessionError> {
    let by_id: HashMap<Uuid, &Message> = entries.iter().map(|m| (m.id, m)).collect();
    let mut path = Vec::new();
    let mut current = Some(leaf_id);
    while let Some(id) = current {
        let Some(entry) = by_id.get(&id) else {
            return Err(SessionError::Missing(format!("node {id} missing in tree")));
        };
        path.push(entry.body.clone());
        current = entry.parent_id;
    }
    path.reverse();
    Ok(path)
}

/// Validates whether `target_id` is a closed turn boundary for branching or
/// setting a session's active leaf.
///
/// # Errors
///
/// [`SessionError::MessageNotFound`] when `target_id` is absent from `entries`,
/// and [`SessionError::InvalidBranchPoint`] when the message is a user message,
/// has a `ToolResult` child, or belongs to a `Done` assistant step with
/// unanswered tool calls.
pub fn is_valid_turn_boundary(target_id: Uuid, entries: &[Message]) -> Result<(), SessionError> {
    let by_id: HashMap<Uuid, &Message> = entries.iter().map(|m| (m.id, m)).collect();
    let Some(&entry) = by_id.get(&target_id) else {
        return Err(SessionError::MessageNotFound);
    };
    if matches!(entry.body, CoreMessage::User { .. }) {
        return Err(SessionError::InvalidBranchPoint);
    }
    let has_tool_result_child = entries.iter().any(|child| {
        child.parent_id == Some(target_id) && matches!(child.body, CoreMessage::ToolResult { .. })
    });
    if has_tool_result_child {
        return Err(SessionError::InvalidBranchPoint);
    }
    if !unanswered_tool_calls_from(&by_id, entry).is_empty() {
        return Err(SessionError::InvalidBranchPoint);
    }
    Ok(())
}

/// Computes any synthetic records required to idempotently close an open turn at `leaf_id`.
#[must_use]
pub fn unclosed_turn_actions(
    entries: &[Message],
    leaf_id: Option<Uuid>,
) -> Vec<UnclosedTurnAction> {
    let Some(lid) = leaf_id else {
        return Vec::new();
    };
    let by_id: HashMap<Uuid, &Message> = entries.iter().map(|m| (m.id, m)).collect();
    let Some(&leaf) = by_id.get(&lid) else {
        return Vec::new();
    };
    if matches!(leaf.body, CoreMessage::User { .. }) {
        let has_child = entries.iter().any(|m| m.parent_id == Some(lid));
        return if has_child {
            Vec::new()
        } else {
            vec![UnclosedTurnAction::AbortedAssistant { parent_id: lid }]
        };
    }
    unanswered_tool_calls_from(&by_id, leaf)
        .into_iter()
        .map(
            |(tool_call_id, tool_name)| UnclosedTurnAction::CancelledToolResult {
                tool_call_id,
                tool_name,
            },
        )
        .collect()
}

fn unanswered_tool_calls_from(
    by_id: &HashMap<Uuid, &Message>,
    start: &Message,
) -> Vec<(String, String)> {
    let mut answered = HashSet::new();
    let mut cursor = Some(start);
    while let Some(node) = cursor {
        match &node.body {
            CoreMessage::ToolResult { tool_call_id, .. } => {
                answered.insert(tool_call_id.as_str());
                cursor = node.parent_id.and_then(|pid| by_id.get(&pid).copied());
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
                        ContentBlock::ToolCall(call) if !answered.contains(call.id.as_str()) => {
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
