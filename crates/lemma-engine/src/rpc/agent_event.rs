use std::collections::BTreeMap;

use buffa::MessageField;
use buffa_types::google::protobuf::Timestamp;
use lemma_core::{ParamValue, TurnParams, WebSearchMode};
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::param_value::KindView as ParamValueKindView;
use lemma_proto::lemma::v1::{
    BlockDelta, InputDelivery, MessageSettled, QueueUpdated, QueuedInput, SessionEvent,
    SessionStatus, StepStarted, TextDelta, ThinkingDelta, ToolCallStarted, ToolCallUpdated,
    TurnError, TurnOutcome, TurnStarted, WatchSessionResponse, WebSearchFinished, WebSearchStarted,
    block_delta, session_event, turn_outcome,
};

use crate::agent::{
    QueueDelivery, QueuedInput as DomainQueuedInput, SessionEvent as DomainSessionEvent,
    SessionEventKind, SessionStatusSnapshot, TurnOutcome as DomainTurnOutcome, WatchFrame,
};
use crate::rpc::failure_mapping;
use crate::rpc::session_mapping::{message_to_proto, web_source_to_proto};

pub(crate) fn web_search_mode_from_proto(mode: Option<v1::WebSearchMode>) -> WebSearchMode {
    match mode {
        Some(v1::WebSearchMode::Off) => WebSearchMode::Off,
        Some(v1::WebSearchMode::Builtin) => WebSearchMode::Builtin,
        Some(v1::WebSearchMode::Tool) => WebSearchMode::Tool,
        None | Some(v1::WebSearchMode::Unspecified) => WebSearchMode::Unspecified,
    }
}

pub(crate) fn turn_params_from_proto(params: Option<&v1::RequestParamsView<'_>>) -> TurnParams {
    let Some(raw) = params else {
        return TurnParams::ModelDefaults;
    };
    let mut map = BTreeMap::new();
    for (key, value) in &raw.values {
        let parsed = match &value.kind {
            Some(ParamValueKindView::Flag(flag)) => ParamValue::Bool(*flag),
            Some(ParamValueKindView::IntVal(n)) => ParamValue::Int(*n),
            Some(ParamValueKindView::FloatVal(n)) => ParamValue::Float(*n),
            Some(ParamValueKindView::StrVal(s)) => ParamValue::Str((*s).to_owned()),
            Some(ParamValueKindView::ListVal(list)) => {
                ParamValue::List(list.items.iter().map(ToString::to_string).collect())
            }
            None => continue,
        };
        map.insert(key.to_string(), parsed);
    }
    TurnParams::Explicit(map)
}

pub(crate) fn watch_frame_to_proto(frame: WatchFrame) -> WatchSessionResponse {
    WatchSessionResponse {
        events: frame.events.into_iter().map(session_event).collect(),
        epoch: frame.epoch,
        reset: frame.reset,
        last_outcome: frame.last_outcome.map(turn_outcome_to_proto).into(),
        ..Default::default()
    }
}

pub(crate) fn status_to_proto(snap: SessionStatusSnapshot) -> SessionStatus {
    SessionStatus {
        session_id: snap.session_id.to_string(),
        active_message_id: snap.active_message_id.map(|id| id.to_string()),
        last_outcome: snap.last_outcome.map(turn_outcome_to_proto).into(),
        updated_at: Timestamp::from(snap.updated_at).into(),
        ..Default::default()
    }
}

fn turn_outcome_to_proto(outcome: DomainTurnOutcome) -> TurnOutcome {
    let kind = match outcome {
        DomainTurnOutcome::Done => turn_outcome::Kind::Done(Box::default()),
        DomainTurnOutcome::Aborted => turn_outcome::Kind::Aborted(Box::default()),
        DomainTurnOutcome::Error { failure } => turn_outcome::Kind::Error(Box::new(TurnError {
            failure: failure_mapping::failure_to_proto(&failure).into(),
            ..Default::default()
        })),
    };
    TurnOutcome {
        kind: Some(kind),
        ..Default::default()
    }
}

fn session_event(ev: DomainSessionEvent) -> SessionEvent {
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
        SessionEventKind::MessageSettled { message } => {
            session_event::Kind::MessageSettled(Box::new(MessageSettled {
                message: MessageField::some(message_to_proto(&message)),
                ..Default::default()
            }))
        }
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
        SessionEventKind::TurnError { failure } => {
            session_event::Kind::TurnError(Box::new(TurnError {
                failure: failure_mapping::failure_to_proto(&failure).into(),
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

#[cfg(test)]
mod tests {
    use std::error::Error;

    use buffa::{Message, MessageView};
    use lemma_core::{Failure, FailureReason, TurnParams, WebSearchMode};
    use lemma_proto::lemma::v1::{
        self, ParamValue, RequestParams, RequestParamsView, StringList, param_value,
    };

    use chrono::Utc;
    use lemma_proto::lemma::v1::{session_event, turn_outcome};

    use crate::agent::{SessionEvent, SessionEventKind, TurnOutcome, WatchFrame};

    use crate::rpc::failure_mapping;

    use super::{turn_params_from_proto, watch_frame_to_proto, web_search_mode_from_proto};

    #[test]
    fn a_failed_turn_travels_with_its_failure_in_events_and_outcomes() {
        let classified = Failure::new(FailureReason::ProviderFailure, "upstream 503".to_owned());
        let frame = WatchFrame {
            events: vec![SessionEvent {
                seq: 1,
                occurred_at: Utc::now(),
                kind: SessionEventKind::TurnError {
                    failure: classified.clone(),
                },
            }],
            epoch: 1,
            reset: false,
            last_outcome: Some(TurnOutcome::Error {
                failure: classified.clone(),
            }),
        };

        let response = watch_frame_to_proto(frame);

        assert!(
            matches!(
                &response.events[0].kind,
                Some(session_event::Kind::TurnError(event))
                    if event.failure.as_option() == Some(&failure_mapping::failure_to_proto(&classified))
            ),
            "the event is a turn error with its failure: {:?}",
            response.events[0]
        );
        let outcome = response
            .last_outcome
            .as_option()
            .and_then(|outcome| outcome.kind.as_ref());
        assert!(
            matches!(
                outcome,
                Some(turn_outcome::Kind::Error(error))
                    if error.failure.as_option() == Some(&failure_mapping::failure_to_proto(&classified))
            ),
            "the outcome is an error with its failure: {response:?}"
        );
    }

    #[test]
    fn proto_mapping_covers_web_modes_and_all_param_values() -> Result<(), Box<dyn Error>> {
        assert_eq!(
            web_search_mode_from_proto(Some(v1::WebSearchMode::Off)),
            WebSearchMode::Off
        );
        assert_eq!(
            web_search_mode_from_proto(Some(v1::WebSearchMode::Builtin)),
            WebSearchMode::Builtin
        );
        assert_eq!(
            web_search_mode_from_proto(Some(v1::WebSearchMode::Tool)),
            WebSearchMode::Tool
        );
        assert_eq!(web_search_mode_from_proto(None), WebSearchMode::Unspecified);
        assert_eq!(turn_params_from_proto(None), TurnParams::ModelDefaults);

        let mut req = RequestParams::default();
        req.values.insert(
            "flag".to_owned(),
            ParamValue {
                kind: Some(param_value::Kind::Flag(true)),
                ..Default::default()
            },
        );
        req.values.insert(
            "int".to_owned(),
            ParamValue {
                kind: Some(param_value::Kind::IntVal(4)),
                ..Default::default()
            },
        );
        req.values.insert(
            "float".to_owned(),
            ParamValue {
                kind: Some(param_value::Kind::FloatVal(0.5)),
                ..Default::default()
            },
        );
        req.values.insert(
            "str".to_owned(),
            ParamValue {
                kind: Some(param_value::Kind::StrVal("high".to_owned())),
                ..Default::default()
            },
        );
        req.values.insert(
            "list".to_owned(),
            ParamValue {
                kind: Some(param_value::Kind::ListVal(Box::new(StringList {
                    items: vec!["END".to_owned()],
                    ..Default::default()
                }))),
                ..Default::default()
            },
        );
        req.values.insert("empty".to_owned(), ParamValue::default());
        let encoded = req.encode_to_vec();
        let view = RequestParamsView::decode_view(&encoded)?;
        let parsed = turn_params_from_proto(Some(&view));
        assert!(matches!(parsed, TurnParams::Explicit(map) if map.len() == 5));
        Ok(())
    }
}
