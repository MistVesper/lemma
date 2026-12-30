use lemma_core::{WebSearchContent, wire};

use crate::agent::{
    ConnectionId, EndedRun, QueueDelivery, QueuedInput, SessionEvent, SessionEventKind,
    SessionListChange, SessionRow, TurnOutcome, WatchFrame,
};
use crate::projection::message::{message, web_search};

pub(crate) fn session_frame(frame: WatchFrame) -> wire::SessionFrame {
    match frame {
        WatchFrame::Events { epoch, events } => wire::SessionFrame::Events(wire::SessionEvents {
            epoch: epoch.cast_signed(),
            events: events.into_iter().map(session_event).collect(),
        }),
        WatchFrame::Reset { epoch } => wire::SessionFrame::Reset(wire::SessionReset {
            epoch: epoch.cast_signed(),
        }),
    }
}

/// `change` as `viewer` sees it.
pub(crate) fn session_list_frame(
    change: SessionListChange,
    viewer: ConnectionId,
) -> wire::SessionListFrame {
    let rows = change.rows.into_iter();
    wire::SessionListFrame {
        reset: change.reset,
        sessions: rows.map(|row| session(row, viewer)).collect(),
        deleted: change.deleted.iter().map(ToString::to_string).collect(),
    }
}

/// `row` as `viewer` sees it.
pub(crate) fn session(row: SessionRow, viewer: ConnectionId) -> wire::Session {
    let stored = row.session;
    wire::Session {
        id: stored.id.to_string(),
        title: stored.title,
        leaf_id: stored.leaf_id.map(|id| id.to_string()),
        updated_at: stored.updated_at.timestamp_millis(),
        directories: stored.directories,
        active_message_id: row.active_message_id.map(|id| id.to_string()),
        last_run: row.last_run.map(ended_run),
        control: session_control(row.controller, viewer),
        draft: row.draft,
    }
}

pub(crate) fn session_control(
    controller: Option<ConnectionId>,
    viewer: ConnectionId,
) -> wire::SessionControl {
    match controller {
        None => wire::SessionControl::Free,
        Some(controller) if controller == viewer => wire::SessionControl::Yours,
        Some(_) => wire::SessionControl::Elsewhere,
    }
}

fn ended_run(run: EndedRun) -> wire::EndedRun {
    wire::EndedRun {
        outcome: turn_outcome(run.outcome),
        ended_at: run.ended_at.timestamp_millis(),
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
            endpoint_id,
            model,
        } => wire::SessionEventKind::TurnStarted(wire::TurnStart {
            message_id: message_id.to_string(),
            parent_id: parent_id.map(|id| id.to_string()),
            content,
            endpoint_id,
            model,
        }),
        SessionEventKind::StepStarted {
            message_id,
            parent_id,
            endpoint_id,
            model,
        } => wire::SessionEventKind::StepStarted(wire::StepStart {
            message_id: message_id.to_string(),
            parent_id: parent_id.to_string(),
            endpoint_id,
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
            wire::SessionEventKind::MessageSettled(Box::new(message(&settled)))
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
        endpoint_id: input.endpoint_id,
        model: input.model,
        delivery,
    }
}
