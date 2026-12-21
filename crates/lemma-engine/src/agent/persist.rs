use chrono::{DateTime, Utc};
use lemma_core::{ApiFormat, ContentBlock, Message, StopReason, TextContent, ToolCall};
use lemma_store::session::{Message as StoredMessage, MessageStatus};
use uuid::Uuid;

use crate::agent::stream::{StepEnd, StepOutcome};
use crate::agent::tool_runtime::ToolOutcome;
use crate::agent::turn_closure::TurnClosure;

pub(crate) const CANCELLED_TOOL_OUTPUT: &str = "Cancelled.";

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
        body: message,
        status: MessageStatus::Done,
        failure: None,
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
    let (status, failure) = match &outcome.end {
        StepEnd::Completed => (MessageStatus::Done, None),
        StepEnd::Failed(failure) => (MessageStatus::Error, Some(failure.clone())),
        StepEnd::Aborted => (MessageStatus::Aborted, None),
    };
    StoredMessage {
        id,
        session_id,
        parent_id: Some(parent_id),
        body: Message::Assistant {
            content: outcome.blocks.clone(),
            stop_reason: outcome.stop_reason,
            usage: outcome.usage,
        },
        status,
        failure,
        model: Some(model.to_owned()),
        provider_id: Some(provider_id),
        api_format: Some(api_format),
        label: None,
        created_at,
    }
}

pub(crate) fn closing_assistant(
    session_id: Uuid,
    parent_id: Uuid,
    turn_meta: Option<(Uuid, &str, ApiFormat)>,
    created_at: DateTime<Utc>,
    closure: &TurnClosure,
) -> StoredMessage {
    let (provider_id, model, api_format) = match turn_meta {
        Some((pid, m, fmt)) => (Some(pid), Some(m.to_owned()), Some(fmt)),
        None => (None, None, None),
    };
    let (status, failure, stop_reason) = match closure {
        TurnClosure::Aborted => (MessageStatus::Aborted, None, StopReason::Aborted),
        TurnClosure::Failed { failure } => (
            MessageStatus::Error,
            Some(failure.clone()),
            StopReason::Stop,
        ),
    };
    StoredMessage {
        id: Uuid::new_v4(),
        session_id,
        parent_id: Some(parent_id),
        body: Message::Assistant {
            content: Vec::new(),
            stop_reason,
            usage: None,
        },
        status,
        failure,
        model,
        provider_id,
        api_format,
        label: None,
        created_at,
    }
}

pub(crate) fn cancelled_tool_result(
    session_id: Uuid,
    parent_id: Uuid,
    tool_call_id: String,
    tool_name: String,
    at: DateTime<Utc>,
) -> StoredMessage {
    settled(
        Uuid::new_v4(),
        session_id,
        Some(parent_id),
        Message::ToolResult {
            tool_call_id,
            tool_name,
            content: vec![ContentBlock::Text(TextContent {
                text: CANCELLED_TOOL_OUTPUT.to_owned(),
            })],
            is_error: true,
            details: None,
            started_at: Some(at),
            finished_at: Some(at),
        },
    )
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

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use lemma_core::{ApiFormat, Failure, FailureReason};
    use lemma_store::session::MessageStatus;
    use uuid::Uuid;

    use crate::agent::turn_closure::TurnClosure;

    use super::closing_assistant;

    #[test]
    fn closing_assistant_records_turn_metadata_and_the_closure_outcome() {
        let pid = Uuid::new_v4();
        let with_meta = closing_assistant(
            Uuid::new_v4(),
            Uuid::new_v4(),
            Some((pid, "gpt-5", ApiFormat::OpenAiResponses)),
            Utc::now(),
            &TurnClosure::Aborted,
        );
        assert_eq!(with_meta.provider_id, Some(pid));
        assert_eq!(with_meta.model.as_deref(), Some("gpt-5"));
        assert_eq!(with_meta.api_format, Some(ApiFormat::OpenAiResponses));
        assert_eq!(with_meta.status, MessageStatus::Aborted);
        assert_eq!(with_meta.failure, None);

        let failure = Failure::new(FailureReason::Internal, "store: disk full".to_owned());
        let without_meta = closing_assistant(
            Uuid::new_v4(),
            Uuid::new_v4(),
            None,
            Utc::now(),
            &TurnClosure::Failed {
                failure: failure.clone(),
            },
        );
        assert_eq!(without_meta.provider_id, None);
        assert_eq!(without_meta.status, MessageStatus::Error);
        assert_eq!(without_meta.failure, Some(failure));
    }
}
