use chrono::{DateTime, Utc};
use lemma_ai::{BoxEventStream, ModelAdapter, ModelError, ModelRequest};
use lemma_core::{Failure, StopReason};
use lemma_workspace::CancelToken;

use crate::agent::session_event::SessionEventKind;

use super::accumulator::Accumulator;
use super::step_outcome::{StepEnd, StepOutcome};

pub(crate) async fn run_stream<O: Fn(DateTime<Utc>, SessionEventKind)>(
    adapter: &ModelAdapter,
    req: ModelRequest,
    has_tools: bool,
    observer: &O,
    cancel: &CancelToken,
) -> StepOutcome {
    let mut acc = Accumulator {
        blocks: Vec::new(),
        open: None,
        usage: None,
        stop_reason: StopReason::Stop,
        pending_thinking: None,
        ended_at: None,
    };
    let streamed = async {
        let stream = adapter.stream(req).await.map_err(|e| e.failure)?;
        drain(&mut acc, stream, observer).await
    };
    let end = tokio::select! {
        result = streamed => match result {
            Ok(()) => StepEnd::Completed,
            Err(failure) => StepEnd::Failed(failure),
        },
        () = cancel.cancelled() => StepEnd::Aborted,
    };
    finalize_outcome(acc, end, has_tools)
}

fn finalize_outcome(mut acc: Accumulator, end: StepEnd, has_tools: bool) -> StepOutcome {
    let ended_at = acc.ended_at.unwrap_or_else(Utc::now);
    acc.close_open(None);
    let stop_reason = match end {
        StepEnd::Aborted => StopReason::Aborted,
        StepEnd::Completed | StepEnd::Failed(_) => acc.stop_reason,
    };
    let mut outcome = StepOutcome {
        blocks: acc.blocks,
        stop_reason,
        usage: acc.usage,
        end,
        ended_at,
    };
    outcome.finish_thinking();
    if matches!(outcome.end, StepEnd::Completed)
        && outcome.stop_reason == StopReason::ToolUse
        && !outcome.calls_tools(has_tools)
    {
        outcome.stop_reason = StopReason::Stop;
    }
    outcome
}

async fn drain<O: Fn(DateTime<Utc>, SessionEventKind)>(
    acc: &mut Accumulator,
    mut stream: BoxEventStream,
    observer: &O,
) -> Result<(), Failure> {
    use futures::StreamExt;

    while let Some(event) = stream.next().await {
        if let Some((at, kind)) = acc.apply(event.map_err(|e: ModelError| e.failure)?) {
            observer(at, kind);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use futures::stream;
    use lemma_ai::{BoxEventStream, ModelAdapter, ModelRequest, StreamEvent};
    use lemma_core::StopReason;
    use lemma_workspace::CancelToken;

    use super::run_stream;

    #[tokio::test]
    async fn completed_tool_use_without_tool_calls_normalizes_stop_reason_to_stop() {
        let adapter = ModelAdapter::scripted(|_| async {
            let events: BoxEventStream = Box::pin(stream::iter([
                Ok(StreamEvent::TextDelta {
                    delta: "ok".to_owned(),
                }),
                Ok(StreamEvent::Done {
                    stop_reason: StopReason::ToolUse,
                    usage: None,
                }),
            ]));
            Ok(events)
        });

        let outcome = run_stream(
            &adapter,
            ModelRequest::default(),
            true,
            &|_, _| {},
            &CancelToken::new(),
        )
        .await;
        assert_eq!(outcome.stop_reason, StopReason::Stop);

        let aborted = super::finalize_outcome(
            super::Accumulator {
                blocks: Vec::new(),
                open: None,
                usage: None,
                stop_reason: StopReason::ToolUse,
                pending_thinking: None,
                ended_at: None,
            },
            super::StepEnd::Aborted,
            true,
        );
        assert_eq!(aborted.stop_reason, StopReason::Aborted);
    }
}
