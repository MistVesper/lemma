use lemma_core::{WebSearchContent, wire};

use crate::agent::{
    QueueDelivery, QueuedInput, SessionEvent, SessionEventKind, SessionStatusSnapshot, TurnOutcome,
    WatchFrame,
};
use crate::projection::message::{message, web_search};

pub(crate) fn session_frame(frame: WatchFrame) -> wire::SessionFrame {
    wire::SessionFrame {
        events: frame.events.into_iter().map(session_event).collect(),
        epoch: frame.epoch.cast_signed(),
        reset: frame.reset,
        last_outcome: frame.last_outcome.map(turn_outcome),
    }
}

pub(crate) fn session_status(status: SessionStatusSnapshot) -> wire::SessionStatus {
    wire::SessionStatus {
        session_id: status.session_id.to_string(),
        active_message_id: status.active_message_id.map(|id| id.to_string()),
        last_outcome: status.last_outcome.map(turn_outcome),
        updated_at: status.updated_at.timestamp_millis(),
    }
}

fn turn_outcome(outcome: TurnOutcome) -> wire::TurnOutcome {
    match outcome {
        TurnOutcome::Done => wire::TurnOutcome::Done,
        TurnOutcome::Aborted => wire::TurnOutcome::Aborted,
        TurnOutcome::Error { failure } => wire::TurnOutcome::Error(failure),
    }
}

fn session_event(event: SessionEvent) -> wire::SessionEvent {
    wire::SessionEvent {
        seq: event.seq.cast_signed(),
        occurred_at: event.occurred_at.timestamp_millis(),
        kind: event_kind(event.kind),
    }
}

fn event_kind(kind: SessionEventKind) -> wire::SessionEventKind {
    match kind {
        SessionEventKind::TurnStarted {
            message_id,
            parent_id,
            content,
            provider_id,
            model,
        } => wire::SessionEventKind::TurnStarted(wire::TurnStart {
            message_id: message_id.to_string(),
            parent_id: parent_id.map(|id| id.to_string()),
            content,
            provider_id: provider_id.to_string(),
            model,
        }),
        SessionEventKind::StepStarted {
            message_id,
            parent_id,
            provider_id,
            model,
        } => wire::SessionEventKind::StepStarted(wire::StepStart {
            message_id: message_id.to_string(),
            parent_id: parent_id.to_string(),
            provider_id: provider_id.to_string(),
            model,
        }),
        SessionEventKind::TextDelta {
            block_index,
            content,
        } => wire::SessionEventKind::TextDelta(block_delta(block_index, content)),
        SessionEventKind::ThinkingDelta {
            block_index,
            content,
        } => wire::SessionEventKind::ThinkingDelta(block_delta(block_index, content)),
        SessionEventKind::ToolCallStarted {
            block_index,
            call_id,
            name,
            arguments,
        } => wire::SessionEventKind::ToolCallStarted(wire::ToolCallStart {
            block_index: block_index.cast_signed(),
            call_id,
            name,
            arguments,
        }),
        SessionEventKind::ToolCallUpdated {
            call_id,
            output_delta,
        } => wire::SessionEventKind::ToolCallUpdated(wire::ToolCallOutput {
            call_id,
            output_delta,
        }),
        SessionEventKind::MessageSettled { message: settled } => {
            wire::SessionEventKind::MessageSettled(message(&settled))
        }
        SessionEventKind::WebSearchStarted {
            block_index,
            id,
            query,
        } => wire::SessionEventKind::WebSearchStarted(wire::WebSearchStart {
            block_index: block_index.cast_signed(),
            id,
            query,
        }),
        SessionEventKind::WebSearchFinished { id, query, sources } => {
            let search = WebSearchContent { id, query, sources };
            wire::SessionEventKind::WebSearchFinished(web_search(search))
        }
        SessionEventKind::QueueUpdated { items } => {
            wire::SessionEventKind::QueueUpdated(items.into_iter().map(queued_input).collect())
        }
        SessionEventKind::TurnDone => wire::SessionEventKind::TurnDone,
        SessionEventKind::TurnAborted => wire::SessionEventKind::TurnAborted,
        SessionEventKind::TurnError { failure } => wire::SessionEventKind::TurnError(failure),
    }
}

fn block_delta(block_index: u32, content: String) -> wire::BlockDelta {
    wire::BlockDelta {
        block_index: block_index.cast_signed(),
        content,
    }
}

fn queued_input(input: QueuedInput) -> wire::QueuedInput {
    let delivery = match input.delivery {
        QueueDelivery::Steer => wire::QueueDelivery::Steer,
        QueueDelivery::FollowUp => wire::QueueDelivery::FollowUp,
    };
    wire::QueuedInput {
        message_id: input.message_id.to_string(),
        content: input.content,
        provider_id: input.provider_id.to_string(),
        model: input.model,
        delivery,
    }
}
