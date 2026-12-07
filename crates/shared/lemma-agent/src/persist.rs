use chrono::{DateTime, Utc};
use uuid::Uuid;

use lemma_core::{ContentBlock, Message, TextContent, ToolCall};
use lemma_model::ApiFormat;
use lemma_session::{Message as StoredMessage, MessageBody, MessageStatus};

use crate::stream::{StepEnd, StepOutcome};
use crate::tool_runtime::ToolOutcome;

pub(crate) fn user(
    id: Uuid,
    session_id: Uuid,
    parent_id: Option<Uuid>,
    text: String,
) -> StoredMessage {
    settled(
        id,
        session_id,
        parent_id,
        Message::User {
            content: vec![ContentBlock::Text(TextContent { text })],
        },
    )
}

pub(crate) fn settled(
    id: Uuid,
    session_id: Uuid,
    parent_id: Option<Uuid>,
    message: Message,
) -> StoredMessage {
    StoredMessage {
        id,
        session_id,
        parent_id,
        body: MessageBody(message),
        status: MessageStatus::Done,
        error: None,
        model: None,
        provider_id: None,
        api_format: None,
        label: None,
        created_at: Utc::now(),
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "maps every immutable assistant record column directly"
)]
pub(crate) fn assistant(
    id: Uuid,
    session_id: Uuid,
    parent_id: Uuid,
    provider_id: Uuid,
    model: &str,
    api_format: ApiFormat,
    created_at: DateTime<Utc>,
    outcome: &StepOutcome,
) -> StoredMessage {
    let (status, error) = match &outcome.end {
        StepEnd::Completed => (MessageStatus::Done, None),
        StepEnd::Failed(message) => (MessageStatus::Error, Some(message.clone())),
        StepEnd::Aborted => (MessageStatus::Aborted, None),
    };
    StoredMessage {
        id,
        session_id,
        parent_id: Some(parent_id),
        body: MessageBody(Message::Assistant {
            content: outcome.blocks.clone(),
            stop_reason: outcome.stop_reason,
            usage: outcome.usage,
        }),
        status,
        error,
        model: Some(model.to_owned()),
        provider_id: Some(provider_id),
        api_format: Some(api_format),
        label: None,
        created_at,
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
