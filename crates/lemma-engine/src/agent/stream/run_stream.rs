use chrono::{DateTime, Utc};

use lemma_core::StopReason;
use lemma_core::{Adapter, BoxEventStream, ModelError, ModelRequest};
use lemma_exec::tool::CancelToken;

use crate::agent::session_event::SessionEventKind;

use super::accumulator::Accumulator;
use super::step_outcome::{StepEnd, StepOutcome};

pub(crate) async fn run_stream<A: Adapter, O: Fn(DateTime<Utc>, SessionEventKind)>(
    adapter: &A,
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
        let stream = adapter.stream(req).await.map_err(|e| e.message)?;
        drain(&mut acc, stream, observer).await
    };
    let end = tokio::select! {
        result = streamed => match result {
            Ok(()) => StepEnd::Completed,
            Err(message) => StepEnd::Failed(message),
        },
        () = cancel.cancelled() => StepEnd::Aborted,
    };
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
    if !outcome.calls_tools(has_tools) {
        outcome.finish_thinking(ended_at);
        if matches!(outcome.end, StepEnd::Completed) && outcome.stop_reason == StopReason::ToolUse {
            outcome.stop_reason = StopReason::Stop;
        }
    }
    outcome
}

async fn drain<O: Fn(DateTime<Utc>, SessionEventKind)>(
    acc: &mut Accumulator,
    mut stream: BoxEventStream,
    observer: &O,
) -> Result<(), String> {
    use futures::StreamExt;

    while let Some(event) = stream.next().await {
        if let Some((at, kind)) = acc.apply(event.map_err(|e: ModelError| e.message)?) {
            observer(at, kind);
        }
    }
    Ok(())
}
