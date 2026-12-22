use chrono::{DateTime, Utc};
use lemma_core::{ContentBlock, Message, TextContent, ToolCall};
use lemma_store::session::{Message as StoredMessage, MessageStatus};
use uuid::Uuid;

use crate::agent::stream::{StepEnd, StepOutcome};
use crate::agent::tool_runtime::ToolOutcome;
use crate::agent::turn::Turn;

pub(crate) fn settled(
    id: Uuid,
    session_id: Uuid,
    parent_id: Option<Uuid>,
    body: Message,
    created_at: DateTime<Utc>,
) -> StoredMessage {
    StoredMessage {
        id,
        session_id,
        parent_id,
        body,
        status: MessageStatus::Done,
        failure: None,
        model: None,
        provider_id: None,
        api_format: None,
        label: None,
        created_at,
    }
}

/// The reply that ends a model step of `turn`, or closes a turn whose binding is unknown.
pub(crate) fn assistant<A>(
    id: Uuid,
    session_id: Uuid,
    parent_id: Option<Uuid>,
    turn: Option<&Turn<A>>,
    outcome: StepOutcome,
    created_at: DateTime<Utc>,
) -> StoredMessage {
    let (status, failure) = match outcome.end {
        StepEnd::Completed => (MessageStatus::Done, None),
        StepEnd::Failed(failure) => (MessageStatus::Error, Some(failure)),
        StepEnd::Aborted => (MessageStatus::Aborted, None),
    };
    let body = Message::Assistant {
        content: outcome.blocks,
        stop_reason: outcome.stop_reason,
        usage: outcome.usage,
    };
    StoredMessage {
        status,
        failure,
        model: turn.map(|turn| turn.model.clone()),
        provider_id: turn.map(|turn| turn.provider_id),
        api_format: turn.map(|turn| turn.api_format),
        ..settled(id, session_id, parent_id, body, created_at)
    }
}

pub(crate) fn user(text: String) -> Message {
    Message::User {
        content: vec![ContentBlock::Text(TextContent { text })],
    }
}

pub(crate) fn tool_result(
    call: &ToolCall,
    outcome: ToolOutcome,
    started_at: DateTime<Utc>,
    finished_at: DateTime<Utc>,
) -> Message {
    Message::ToolResult {
        tool_call_id: call.id.clone(),
        tool_name: call.name.clone(),
        content: vec![ContentBlock::Text(TextContent {
            text: outcome.content,
        })],
        is_error: outcome.is_error,
        details: outcome.details,
        started_at: Some(started_at),
        finished_at: Some(finished_at),
    }
}
