use buffa_types::google::protobuf::Timestamp;
use lemma_agent::{
    QueueDelivery, QueuedInput as DomainQueuedInput, SessionEvent as DomainSessionEvent,
    SessionEventKind,
};
use lemma_proto::lemma::v1::{
    BlockDelta, InputDelivery, QueueUpdated, QueuedInput, SessionEvent, StepStarted, TextDelta,
    ThinkingDelta, ToolCallFinished, ToolCallStarted, ToolCallUpdated, TurnError, TurnStarted,
    WebSearchFinished, WebSearchStarted, block_delta, session_event,
};

use crate::session_mapping::web_source_to_proto;

pub(crate) fn session_event(ev: DomainSessionEvent) -> SessionEvent {
    let kind = match ev.kind {
        SessionEventKind::TurnStarted {
            message_id,
            parent_id,
            content,
            provider_id,
            model,
        } => session_event::Kind::TurnStarted(Box::new(TurnStarted {
            message_id: message_id.to_string(),
            parent_id: parent_id.map(|id| id.to_string()),
            content,
            provider_id: provider_id.to_string(),
            model,
            ..Default::default()
        })),
        SessionEventKind::StepStarted {
            message_id,
            parent_id,
            provider_id,
            model,
        } => session_event::Kind::StepStarted(Box::new(StepStarted {
            message_id: message_id.to_string(),
            parent_id: parent_id.to_string(),
            provider_id: provider_id.to_string(),
            model,
            ..Default::default()
        })),
        SessionEventKind::TextDelta {
            block_index,
            content,
        } => session_event::Kind::BlockDelta(Box::new(BlockDelta {
            block_index,
            part: Some(block_delta::Part::Text(Box::new(TextDelta {
                content,
                ..Default::default()
            }))),
            ..Default::default()
        })),
        SessionEventKind::ThinkingDelta {
            block_index,
            content,
        } => session_event::Kind::BlockDelta(Box::new(BlockDelta {
            block_index,
            part: Some(block_delta::Part::Thinking(Box::new(ThinkingDelta {
                content,
                ..Default::default()
            }))),
            ..Default::default()
        })),
        SessionEventKind::ToolCallStarted {
            block_index,
            call_id,
            name,
            arguments,
        } => session_event::Kind::ToolCallStarted(Box::new(ToolCallStarted {
            block_index,
            call_id,
            name,
            arguments,
            ..Default::default()
        })),
        SessionEventKind::ToolCallUpdated {
            call_id,
            output_delta,
        } => session_event::Kind::ToolCallUpdated(Box::new(ToolCallUpdated {
            call_id,
            output_delta,
            ..Default::default()
        })),
        SessionEventKind::ToolCallFinished {
            call_id,
            content,
            is_error,
            details,
        } => session_event::Kind::ToolCallFinished(Box::new(ToolCallFinished {
            call_id,
            content,
            is_error,
            details: details
                .as_ref()
                .and_then(|value| serde_json::to_string(value).ok())
                .unwrap_or_default(),
            ..Default::default()
        })),
        SessionEventKind::WebSearchStarted {
            block_index,
            id,
            query,
        } => session_event::Kind::WebSearchStarted(Box::new(WebSearchStarted {
            block_index,
            id,
            query,
            ..Default::default()
        })),
        SessionEventKind::WebSearchFinished { id, query, sources } => {
            session_event::Kind::WebSearchFinished(Box::new(WebSearchFinished {
                id,
                query,
                sources: sources.iter().map(web_source_to_proto).collect(),
                ..Default::default()
            }))
        }
        SessionEventKind::QueueUpdated { items } => {
            session_event::Kind::QueueUpdated(Box::new(QueueUpdated {
                items: items.into_iter().map(queued_input).collect(),
                ..Default::default()
            }))
        }
        SessionEventKind::TurnDone => session_event::Kind::TurnDone(Box::default()),
        SessionEventKind::TurnAborted => session_event::Kind::TurnAborted(Box::default()),
        SessionEventKind::TurnError { message } => {
            session_event::Kind::TurnError(Box::new(TurnError {
                message,
                ..Default::default()
            }))
        }
    };
    SessionEvent {
        seq: ev.seq,
        occurred_at: Timestamp::from(ev.occurred_at).into(),
        kind: Some(kind),
        ..Default::default()
    }
}

fn queued_input(item: DomainQueuedInput) -> QueuedInput {
    let delivery = match item.delivery {
        QueueDelivery::Steer => InputDelivery::Steer,
        QueueDelivery::FollowUp => InputDelivery::FollowUp,
    };
    QueuedInput {
        message_id: item.message_id.to_string(),
        content: item.content,
        provider_id: item.provider_id.to_string(),
        model: item.model,
        delivery: delivery.into(),
        ..Default::default()
    }
}
