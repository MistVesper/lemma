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
    id: u64,
    on_idle_unwatched: F,
}

impl<A: Send + Sync + 'static, F: Fn() + Send + Sync + 'static> WatcherGuard<A, F> {
    fn new(slot: Arc<SessionSlot<A>>, after_seq: u64, on_idle_unwatched: F) -> Self {
        let id = slot.add_watcher(after_seq);
        Self {
            slot,
            id,
            on_idle_unwatched,
        }
    }
}

impl<A: Send + Sync + 'static, F: Fn() + Send + Sync + 'static> Drop for WatcherGuard<A, F> {
    fn drop(&mut self) {
        if self.slot.remove_watcher(self.id) == 0 && !self.slot.is_running() {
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
    guard: WatcherGuard<A, F>,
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
        guard: WatcherGuard::new(slot, after_seq, on_idle_unwatched),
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
    let mut step;

    loop {
        if cursor.shutdown.is_cancelled() {
            return None;
        }
        step = inspect_state(&mut cursor, &mut batch, &mut has_structural);
        if step.deleted {
            return None;
        }
        if step.reset {
            return Some((step.reset_frame(), cursor));
        }
        if !batch.is_empty() {
            if !step.running || has_structural || cursor.coalesce_window.is_zero() {
                return Some((step.frame(batch), cursor));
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
        tokio::select! {
            biased;
            () = cursor.shutdown.cancelled() => break,
            () = time::sleep_until(deadline) => break,
            _ = cursor.rx.changed() => {}
        }
        step = inspect_state(&mut cursor, &mut batch, &mut has_structural);
        if step.reset {
            return Some((step.reset_frame(), cursor));
        }
        if step.deleted || !step.running || has_structural {
            break;
        }
    }
    Some((step.frame(batch), cursor))
}

#[derive(Default)]
struct InspectStep {
    epoch: u64,
    last_outcome: Option<TurnOutcome>,
    running: bool,
    deleted: bool,
    reset: bool,
}

impl InspectStep {
    fn frame(self, events: Vec<SessionEvent>) -> WatchFrame {
        WatchFrame {
            events,
            epoch: self.epoch,
            reset: false,
            last_outcome: self.last_outcome,
        }
    }

    fn reset_frame(self) -> WatchFrame {
        WatchFrame {
            events: Vec::new(),
            epoch: self.epoch,
            reset: true,
            last_outcome: self.last_outcome,
        }
    }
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
    cursor.rx.mark_unchanged();
    let expected_epoch = (cursor.initial && cursor.req_epoch != 0).then_some(cursor.req_epoch);
    cursor.initial = false;
    let watcher = cursor.guard.id;
    let cursor_seq = &mut cursor.cursor_seq;
    let mut step = InspectStep::default();
    cursor.guard.slot.state.send_if_modified(|state| {
        step = read_events(
            state,
            watcher,
            cursor_seq,
            expected_epoch,
            batch,
            has_structural,
        );
        false
    });
    step
}

fn read_events<A>(
    state: &mut SlotState<A>,
    watcher: u64,
    cursor_seq: &mut u64,
    expected_epoch: Option<u64>,
    batch: &mut Vec<SessionEvent>,
    has_structural: &mut bool,
) -> InspectStep {
    let step = InspectStep {
        epoch: state.epoch,
        last_outcome: state.last_outcome.clone(),
        running: state.running,
        deleted: false,
        reset: false,
    };
    if state.deleted {
        return InspectStep {
            running: false,
            deleted: true,
            ..step
        };
    }

    let epoch_mismatch = expected_epoch.is_some_and(|epoch| epoch != state.epoch);
    let next_cursor = cursor_seq.saturating_add(1);
    let seq_expired =
        (*cursor_seq > 0 && next_cursor < state.base_seq) || *cursor_seq >= state.next_seq;
    let reset = epoch_mismatch || seq_expired || state.is_lagging(watcher);
    let start_idx = if *cursor_seq == 0 {
        0
    } else {
        usize::try_from(next_cursor.saturating_sub(state.base_seq)).unwrap_or(state.events.len())
    };
    if !reset {
        if start_idx >= state.events.len() {
            return step;
        }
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
    }
    *cursor_seq = state.next_seq.saturating_sub(1);
    state.record_consumed(watcher, *cursor_seq);
    InspectStep { reset, ..step }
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

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use chrono::Utc;
    use futures::{Stream, StreamExt};
    use lemma_exec::tool::CancelToken;
    use tokio::time;
    use uuid::Uuid;

    use crate::agent::session_event::{SessionEventKind, TurnOutcome, WatchFrame};
    use crate::agent::session_slot::SessionSlot;
    use crate::agent::tool_retention::LAG_LIMIT_BYTES;

    use super::watch_frames;

    const CHUNK_BYTES: usize = 16 * 1024;

    fn noop_idle() {}

    fn watch(
        slot: &Arc<SessionSlot<()>>,
        after_seq: u64,
        coalesce_window: Duration,
    ) -> impl Stream<Item = WatchFrame> + use<> {
        watch_frames(
            Arc::clone(slot),
            after_seq,
            0,
            coalesce_window,
            CancelToken::new(),
            noop_idle,
        )
    }

    fn tool_chunk(content: &str) -> SessionEventKind {
        SessionEventKind::ToolCallUpdated {
            call_id: "c1".to_owned(),
            output_delta: content.to_owned(),
        }
    }

    fn lettered_chunks() -> Vec<String> {
        (b'a'..=b'h')
            .map(|letter| char::from(letter).to_string().repeat(CHUNK_BYTES))
            .collect()
    }

    fn flood_past_lag_limit(slot: &SessionSlot<()>) {
        let chunk = "x".repeat(64 * 1024);
        for _ in 0..LAG_LIMIT_BYTES / chunk.len() + 4 {
            slot.emit_at(Utc::now(), tool_chunk(&chunk));
        }
    }

    fn tool_output(frames: &[WatchFrame]) -> String {
        frames
            .iter()
            .flat_map(|frame| &frame.events)
            .filter_map(|ev| match &ev.kind {
                SessionEventKind::ToolCallUpdated { output_delta, .. } => {
                    Some(output_delta.as_str())
                }
                _ => None,
            })
            .collect()
    }

    fn retained_tool_bytes(slot: &SessionSlot<()>) -> usize {
        slot.state
            .borrow()
            .events
            .iter()
            .map(|ev| match &ev.kind {
                SessionEventKind::ToolCallUpdated { output_delta, .. } => output_delta.len(),
                _ => 0,
            })
            .sum()
    }

    #[tokio::test]
    async fn a_watcher_that_reads_late_still_receives_every_tool_chunk() {
        let slot: Arc<SessionSlot<()>> = Arc::new(SessionSlot::default());
        slot.start_run(Uuid::new_v4(), CancelToken::new());
        let late = watch(&slot, 0, Duration::ZERO);
        let chunks = lettered_chunks();
        for chunk in &chunks {
            slot.emit_at(Utc::now(), tool_chunk(chunk));
        }
        let _ =
            slot.finish_with_terminal(SessionEventKind::TurnDone, TurnOutcome::Done, Utc::now());

        let output = tool_output(&late.collect::<Vec<_>>().await);
        assert!(
            output == chunks.concat(),
            "late watcher received {} of {} bytes",
            output.len(),
            chunks.len() * CHUNK_BYTES
        );

        let replay = tool_output(&watch(&slot, 0, Duration::ZERO).collect::<Vec<_>>().await);
        let expected = format!(
            "{}{}\n[65536 bytes omitted]\n{}{}",
            chunks[0], chunks[1], chunks[6], chunks[7]
        );
        assert!(
            replay == expected,
            "replay keeps the head and tail around one marker, got {} bytes",
            replay.len()
        );
    }

    #[tokio::test]
    async fn a_watcher_past_the_lag_limit_resets_and_retention_stays_bounded() {
        let slot: Arc<SessionSlot<()>> = Arc::new(SessionSlot::default());
        slot.start_run(Uuid::new_v4(), CancelToken::new());
        let mut stalled = Box::pin(watch(&slot, 0, Duration::ZERO));
        slot.emit_at(
            Utc::now(),
            SessionEventKind::TextDelta {
                block_index: 0,
                content: "before the tool".to_owned(),
            },
        );
        flood_past_lag_limit(&slot);

        let retained = retained_tool_bytes(&slot);
        assert!(retained < 3 * 64 * 1024, "retained {retained} bytes");
        let frame = stalled.next().await;
        assert!(
            frame.is_some_and(|frame| frame.reset && frame.events.is_empty()),
            "stalled watcher receives a reset frame"
        );

        slot.emit_at(Utc::now(), tool_chunk("after reset"));
        let frame = stalled.next().await;
        assert_eq!(
            frame.map(|frame| tool_output(&[frame])),
            Some("after reset".to_owned())
        );
    }

    #[tokio::test]
    async fn a_watcher_that_lags_while_coalescing_receives_a_reset_frame() {
        let slot: Arc<SessionSlot<()>> = Arc::new(SessionSlot::default());
        slot.start_run(Uuid::new_v4(), CancelToken::new());
        let mut coalescing = Box::pin(watch(&slot, 0, Duration::from_secs(5)));
        slot.emit_at(
            Utc::now(),
            SessionEventKind::TextDelta {
                block_index: 0,
                content: "a".to_owned(),
            },
        );
        assert!(
            futures::poll!(coalescing.next()).is_pending(),
            "watcher waits inside its coalescing window"
        );
        flood_past_lag_limit(&slot);

        let frame = coalescing.next().await;
        assert!(
            frame.is_some_and(|frame| frame.reset && frame.events.is_empty()),
            "lag inside the coalescing window yields a reset frame"
        );
    }

    #[tokio::test]
    async fn resuming_inside_omitted_tool_output_resets_the_watcher() {
        let slot: Arc<SessionSlot<()>> = Arc::new(SessionSlot::default());
        slot.start_run(Uuid::new_v4(), CancelToken::new());
        let first_seq = slot.state.borrow().next_seq;
        let chunks = lettered_chunks();
        for chunk in &chunks {
            slot.emit_at(Utc::now(), tool_chunk(chunk));
        }
        let _ =
            slot.finish_with_terminal(SessionEventKind::TurnDone, TurnOutcome::Done, Utc::now());

        let inside: Vec<_> = watch(&slot, first_seq + 3, Duration::ZERO).collect().await;
        assert!(
            inside.first().is_some_and(|frame| frame.reset),
            "resuming inside the omitted range resets"
        );

        let before: Vec<_> = watch(&slot, first_seq + 1, Duration::ZERO).collect().await;
        let output = tool_output(&before);
        let expected = format!("\n[65536 bytes omitted]\n{}{}", chunks[6], chunks[7]);
        assert!(
            before.iter().all(|frame| !frame.reset) && output == expected,
            "resuming before the omitted range shows the marker, got {} bytes",
            output.len()
        );
    }

    #[tokio::test]
    async fn a_cursor_at_the_largest_sequence_resets_instead_of_overflowing() {
        let slot: Arc<SessionSlot<()>> = Arc::new(SessionSlot::default());
        slot.start_run(Uuid::new_v4(), CancelToken::new());
        slot.emit_at(Utc::now(), tool_chunk("output"));
        let _ =
            slot.finish_with_terminal(SessionEventKind::TurnDone, TurnOutcome::Done, Utc::now());

        let frames: Vec<_> = watch(&slot, u64::MAX, Duration::ZERO).collect().await;
        assert!(
            frames
                .first()
                .is_some_and(|frame| frame.reset && frame.events.is_empty()),
            "a cursor past the retained events resets: {frames:?}"
        );
    }

    fn text_delta(content: &str) -> SessionEventKind {
        SessionEventKind::TextDelta {
            block_index: 0,
            content: content.to_owned(),
        }
    }

    fn thinking_delta(content: &str) -> SessionEventKind {
        SessionEventKind::ThinkingDelta {
            block_index: 0,
            content: content.to_owned(),
        }
    }

    fn event_kinds(frames: &[WatchFrame]) -> Vec<Vec<SessionEventKind>> {
        frames
            .iter()
            .map(|frame| frame.events.iter().map(|ev| ev.kind.clone()).collect())
            .collect()
    }

    fn running_slot() -> Arc<SessionSlot<()>> {
        let slot: Arc<SessionSlot<()>> = Arc::new(SessionSlot::default());
        slot.start_run(Uuid::new_v4(), CancelToken::new());
        slot
    }

    fn finish(slot: &SessionSlot<()>) {
        let _ =
            slot.finish_with_terminal(SessionEventKind::TurnDone, TurnOutcome::Done, Utc::now());
    }

    #[tokio::test]
    async fn a_watch_opened_after_shutdown_ends_without_frames() {
        let slot = running_slot();
        slot.emit_at(Utc::now(), text_delta("a"));
        let shutdown = CancelToken::new();
        shutdown.cancel();

        let frames: Vec<_> = watch_frames(slot, 0, 0, Duration::ZERO, shutdown, noop_idle)
            .collect()
            .await;

        assert!(frames.is_empty(), "{frames:?}");
    }

    #[tokio::test]
    async fn a_watch_on_an_idle_session_without_events_ends_without_frames() {
        let slot: Arc<SessionSlot<()>> = Arc::new(SessionSlot::default());

        let frames: Vec<_> = watch(&slot, 0, Duration::from_millis(20)).collect().await;

        assert!(frames.is_empty(), "{frames:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn deltas_inside_one_coalescing_window_arrive_merged_in_one_frame() {
        let slot = running_slot();
        let producer = Arc::clone(&slot);
        let task = tokio::spawn(async move {
            time::sleep(Duration::from_millis(10)).await;
            producer.emit_at(Utc::now(), tool_chunk(""));
            producer.emit_at(Utc::now(), text_delta("a"));
            time::sleep(Duration::from_millis(10)).await;
            producer.emit_at(Utc::now(), text_delta("b"));
            time::sleep(Duration::from_millis(90)).await;
            producer.emit_at(Utc::now(), thinking_delta("t1"));
            time::sleep(Duration::from_millis(10)).await;
            producer.emit_at(Utc::now(), thinking_delta("t2"));
            producer.emit_at(Utc::now(), tool_chunk("o1"));
            producer.emit_at(Utc::now(), tool_chunk("o2"));
            finish(&producer);
        });

        let frames: Vec<_> = watch(&slot, 0, Duration::from_millis(60)).collect().await;
        assert!(task.await.is_ok(), "producer task panicked");

        assert_eq!(
            event_kinds(&frames),
            [
                vec![text_delta("ab")],
                vec![
                    thinking_delta("t1t2"),
                    tool_chunk("o1o2"),
                    SessionEventKind::TurnDone
                ],
            ],
            "the window closes the first frame; the terminal event closes the second"
        );
    }

    #[tokio::test]
    async fn a_finished_turn_replays_as_one_merged_frame() {
        let slot = running_slot();
        slot.emit_at(Utc::now(), text_delta("a"));
        slot.emit_at(Utc::now(), text_delta("b"));
        finish(&slot);

        let frames: Vec<_> = watch(&slot, 0, Duration::ZERO).collect().await;

        assert_eq!(
            event_kinds(&frames),
            [vec![text_delta("ab"), SessionEventKind::TurnDone]]
        );
    }

    #[tokio::test]
    async fn a_watch_resuming_a_stale_epoch_receives_one_reset_frame() {
        let slot = running_slot();
        slot.emit_at(Utc::now(), text_delta("a"));
        finish(&slot);
        let stale_epoch = slot.state.borrow().epoch.wrapping_add(1);

        let frames: Vec<_> = watch_frames(
            Arc::clone(&slot),
            0,
            stale_epoch,
            Duration::ZERO,
            CancelToken::new(),
            noop_idle,
        )
        .collect()
        .await;

        assert!(
            matches!(frames.as_slice(), [frame] if frame.reset && frame.events.is_empty()),
            "{frames:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn shutdown_while_waiting_for_events_ends_the_watch() {
        let slot = running_slot();
        let shutdown = CancelToken::new();
        let trigger = shutdown.clone();
        let task = tokio::spawn(async move {
            time::sleep(Duration::from_millis(15)).await;
            trigger.cancel();
        });

        let frames: Vec<_> =
            watch_frames(slot, 0, 0, Duration::from_millis(40), shutdown, noop_idle)
                .collect()
                .await;
        assert!(task.await.is_ok(), "shutdown task panicked");

        assert!(frames.is_empty(), "{frames:?}");
    }

    #[tokio::test(start_paused = true)]
    async fn shutdown_inside_the_coalescing_window_flushes_the_pending_frame() {
        let slot = running_slot();
        slot.emit_at(Utc::now(), text_delta("c"));
        let shutdown = CancelToken::new();
        let trigger = shutdown.clone();
        let task = tokio::spawn(async move {
            time::sleep(Duration::from_millis(10)).await;
            trigger.cancel();
        });

        let frames: Vec<_> =
            watch_frames(slot, 0, 0, Duration::from_millis(80), shutdown, noop_idle)
                .collect()
                .await;
        assert!(task.await.is_ok(), "shutdown task panicked");

        assert_eq!(event_kinds(&frames), [vec![text_delta("c")]]);
    }

    #[tokio::test(start_paused = true)]
    async fn deleting_the_session_ends_a_waiting_watch() {
        let slot = running_slot();
        slot.emit_at(Utc::now(), text_delta("seen"));
        let caught_up = slot.state.borrow().next_seq.saturating_sub(1);
        let deleter = Arc::clone(&slot);
        let task = tokio::spawn(async move {
            time::sleep(Duration::from_millis(10)).await;
            deleter.mark_deleted();
        });

        let frames: Vec<_> = watch(&slot, caught_up, Duration::from_millis(20))
            .collect()
            .await;
        assert!(task.await.is_ok(), "delete task panicked");

        assert!(frames.is_empty(), "{frames:?}");
    }
}
