use std::sync::Arc;
use std::time::Duration;

use futures::{Stream, stream};
use lemma_exec::tool::CancelToken;
use tokio::sync::watch;
use tokio::time::{self, Instant};

use crate::agent::session_event::{SessionEvent, SessionEventKind, TurnOutcome, WatchFrame};
use crate::agent::session_slot::SessionSlot;
use crate::agent::slot_state::SlotState;

struct WatcherGuard<A: Send + Sync + 'static, F: Fn() + Send + Sync + 'static> {
    slot: Arc<SessionSlot<A>>,
    on_idle_unwatched: F,
}

impl<A: Send + Sync + 'static, F: Fn() + Send + Sync + 'static> WatcherGuard<A, F> {
    fn new(slot: Arc<SessionSlot<A>>, on_idle_unwatched: F) -> Self {
        slot.add_watcher();
        Self {
            slot,
            on_idle_unwatched,
        }
    }
}

impl<A: Send + Sync + 'static, F: Fn() + Send + Sync + 'static> Drop for WatcherGuard<A, F> {
    fn drop(&mut self) {
        if self.slot.remove_watcher() == 0 && !self.slot.is_running() {
            (self.on_idle_unwatched)();
        }
    }
}

struct WatchCursor<A: Send + Sync + 'static, F: Fn() + Send + Sync + 'static> {
    rx: watch::Receiver<SlotState<A>>,
    cursor_seq: u64,
    req_epoch: u64,
    initial: bool,
    coalesce_window: Duration,
    shutdown: CancelToken,
    _guard: WatcherGuard<A, F>,
}

pub(crate) fn watch_frames<A, F>(
    slot: Arc<SessionSlot<A>>,
    after_seq: u64,
    req_epoch: u64,
    coalesce_window: Duration,
    shutdown: CancelToken,
    on_idle_unwatched: F,
) -> impl Stream<Item = WatchFrame> + Send + 'static
where
    A: Send + Sync + 'static,
    F: Fn() + Send + Sync + 'static,
{
    let rx = slot.state.subscribe();
    let state = WatchCursor {
        rx,
        cursor_seq: after_seq,
        req_epoch,
        initial: true,
        coalesce_window,
        shutdown,
        _guard: WatcherGuard::new(slot, on_idle_unwatched),
    };
    stream::unfold(state, next_frame)
}

async fn next_frame<A, F>(mut cursor: WatchCursor<A, F>) -> Option<(WatchFrame, WatchCursor<A, F>)>
where
    A: Send + Sync + 'static,
    F: Fn() + Send + Sync + 'static,
{
    let mut batch: Vec<SessionEvent> = Vec::new();
    let mut has_structural = false;
    let mut epoch;
    let mut last_outcome: Option<TurnOutcome>;

    loop {
        if cursor.shutdown.is_cancelled() {
            return None;
        }
        let step = inspect_state(&mut cursor, &mut batch, &mut has_structural);
        epoch = step.epoch;
        last_outcome = step.last_outcome;
        if step.deleted {
            return None;
        }
        if step.reset {
            let frame = WatchFrame {
                events: Vec::new(),
                epoch,
                reset: true,
                last_outcome,
            };
            return Some((frame, cursor));
        }
        if !batch.is_empty() {
            if !step.running || has_structural || cursor.coalesce_window.is_zero() {
                let frame = WatchFrame {
                    events: batch,
                    epoch,
                    reset: false,
                    last_outcome,
                };
                return Some((frame, cursor));
            }
            break;
        }
        if !step.running {
            return None;
        }
        let changed = tokio::select! {
            biased;
            () = cursor.shutdown.cancelled() => return None,
            res = cursor.rx.changed() => res,
        };
        changed.ok()?;
    }

    let deadline = Instant::now() + cursor.coalesce_window;
    loop {
        let wait = tokio::select! {
            biased;
            () = cursor.shutdown.cancelled() => break,
            () = time::sleep_until(deadline) => break,
            res = cursor.rx.changed() => res,
        };
        if wait.is_err() {
            break;
        }
        let step = inspect_state(&mut cursor, &mut batch, &mut has_structural);
        epoch = step.epoch;
        last_outcome = step.last_outcome;
        if step.deleted || step.reset || !step.running || has_structural {
            break;
        }
    }

    let frame = WatchFrame {
        events: batch,
        epoch,
        reset: false,
        last_outcome,
    };
    Some((frame, cursor))
}

struct InspectStep {
    epoch: u64,
    last_outcome: Option<TurnOutcome>,
    running: bool,
    deleted: bool,
    reset: bool,
}

fn inspect_state<A, F>(
    cursor: &mut WatchCursor<A, F>,
    batch: &mut Vec<SessionEvent>,
    has_structural: &mut bool,
) -> InspectStep
where
    A: Send + Sync + 'static,
    F: Fn() + Send + Sync + 'static,
{
    let state = cursor.rx.borrow_and_update();
    let (epoch, last_outcome, running) = (state.epoch, state.last_outcome.clone(), state.running);
    if state.deleted {
        return InspectStep {
            epoch,
            last_outcome,
            running: false,
            deleted: true,
            reset: false,
        };
    }
    let is_initial = cursor.initial;
    cursor.initial = false;

    let epoch_mismatch = is_initial && cursor.req_epoch != 0 && cursor.req_epoch != epoch;
    let seq_expired = (cursor.cursor_seq > 0 && cursor.cursor_seq + 1 < state.base_seq)
        || cursor.cursor_seq >= state.next_seq;
    if epoch_mismatch || seq_expired {
        cursor.cursor_seq = state.next_seq.saturating_sub(1);
        return InspectStep {
            epoch,
            last_outcome,
            running,
            deleted: false,
            reset: true,
        };
    }

    let start_idx = if cursor.cursor_seq == 0 {
        0
    } else {
        usize::try_from((cursor.cursor_seq + 1).saturating_sub(state.base_seq))
            .unwrap_or(state.events.len())
    };
    if start_idx < state.events.len() {
        for ev in &state.events[start_idx..] {
            if matches!(&ev.kind, SessionEventKind::ToolCallUpdated { output_delta, .. } if output_delta.is_empty())
            {
                continue;
            }
            if !is_delta(ev) {
                *has_structural = true;
            }
            push_coalesced(batch, ev);
        }
        cursor.cursor_seq = state.next_seq.saturating_sub(1);
    }

    InspectStep {
        epoch,
        last_outcome,
        running,
        deleted: false,
        reset: false,
    }
}

fn is_delta(ev: &SessionEvent) -> bool {
    matches!(
        &ev.kind,
        SessionEventKind::TextDelta { .. }
            | SessionEventKind::ThinkingDelta { .. }
            | SessionEventKind::ToolCallUpdated { .. }
    )
}

fn push_coalesced(batch: &mut Vec<SessionEvent>, incoming: &SessionEvent) {
    if let Some(last) = batch.last_mut() {
        let merged = match (&mut last.kind, &incoming.kind) {
            (
                SessionEventKind::TextDelta {
                    block_index: a,
                    content: prev,
                },
                SessionEventKind::TextDelta {
                    block_index: b,
                    content: next,
                },
            )
            | (
                SessionEventKind::ThinkingDelta {
                    block_index: a,
                    content: prev,
                },
                SessionEventKind::ThinkingDelta {
                    block_index: b,
                    content: next,
                },
            ) if *a == *b => {
                prev.push_str(next);
                true
            }
            (
                SessionEventKind::ToolCallUpdated {
                    call_id: a,
                    output_delta: prev,
                },
                SessionEventKind::ToolCallUpdated {
                    call_id: b,
                    output_delta: next,
                },
            ) if *a == *b => {
                prev.push_str(next);
                true
            }
            _ => false,
        };
        if merged {
            last.seq = incoming.seq;
            last.occurred_at = incoming.occurred_at;
            return;
        }
    }
    batch.push(incoming.clone());
}
