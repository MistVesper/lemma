use std::mem;
use std::sync::Arc;
use std::time::Duration;

use futures::{Stream, stream};
use lemma_exec::tool::CancelToken;
use tokio::sync::watch;
use tokio::time::{self, Instant};

use crate::agent::open_sessions::OpenSessions;
use crate::agent::session_event::{SessionEvent, SessionEventKind, TurnOutcome, WatchFrame};
use crate::agent::session_handle::SessionHandle;
use crate::agent::slot_state::SlotState;

const COALESCE_WINDOW: Duration = Duration::from_millis(16);

struct WatcherGuard<A> {
    open_sessions: Arc<OpenSessions<A>>,
    handle: Arc<SessionHandle<A>>,
    id: u64,
    /// Sequence number up to which this watcher received events; 0 when it received none.
    received_seq: u64,
}

impl<A> Drop for WatcherGuard<A> {
    fn drop(&mut self) {
        self.handle.slot.remove_watcher(self.id);
        if self.received_seq >= self.handle.slot.state.borrow().base_seq {
            self.open_sessions
                .release_watched_run(self.handle.session_id);
        }
    }
}

struct WatchCursor<A> {
    rx: watch::Receiver<SlotState<A>>,
    cursor_seq: u64,
    req_epoch: u64,
    initial: bool,
    shutdown: CancelToken,
    guard: WatcherGuard<A>,
}

impl<A> WatchCursor<A> {
    fn deliver(mut self, step: InspectStep, batch: Vec<SessionEvent>) -> (WatchFrame, Self) {
        self.guard.received_seq = self.cursor_seq;
        (step.frame(batch), self)
    }
}

pub(crate) fn watch_frames<A: Send + Sync + 'static>(
    open_sessions: Arc<OpenSessions<A>>,
    handle: Arc<SessionHandle<A>>,
    after_seq: u64,
    req_epoch: u64,
) -> impl Stream<Item = WatchFrame> + Send + 'static {
    let cursor = WatchCursor {
        rx: handle.slot.state.subscribe(),
        cursor_seq: after_seq,
        req_epoch,
        initial: true,
        shutdown: open_sessions.shutdown.clone(),
        guard: WatcherGuard {
            id: handle.slot.add_watcher(after_seq),
            received_seq: 0,
            open_sessions,
            handle,
        },
    };
    stream::unfold(cursor, next_frame)
}

async fn next_frame<A>(mut cursor: WatchCursor<A>) -> Option<(WatchFrame, WatchCursor<A>)> {
    let mut batch: Vec<SessionEvent> = Vec::new();
    let mut has_structural = false;
    let mut step;

    loop {
        if cursor.shutdown.is_cancelled() {
            return None;
        }
        let initial = mem::take(&mut cursor.initial);
        step = inspect_state(&mut cursor, initial, &mut batch, &mut has_structural);
        if step.deleted {
            return None;
        }
        if step.reset {
            return Some((step.reset_frame(), cursor));
        }
        if !batch.is_empty() {
            if !step.running || has_structural {
                return Some(cursor.deliver(step, batch));
            }
            break;
        }
        if !step.running {
            return initial.then(|| (step.reset_frame(), cursor));
        }
        let changed = tokio::select! {
            biased;
            () = cursor.shutdown.cancelled() => return None,
            res = cursor.rx.changed() => res,
        };
        changed.ok()?;
    }

    let deadline = Instant::now() + COALESCE_WINDOW;
    loop {
        tokio::select! {
            biased;
            () = cursor.shutdown.cancelled() => return None,
            () = time::sleep_until(deadline) => break,
            _ = cursor.rx.changed() => {}
        }
        step = inspect_state(&mut cursor, false, &mut batch, &mut has_structural);
        if step.reset {
            return Some((step.reset_frame(), cursor));
        }
        if step.deleted || !step.running || has_structural {
            break;
        }
    }
    (!cursor.shutdown.is_cancelled()).then(|| cursor.deliver(step, batch))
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

fn inspect_state<A>(
    cursor: &mut WatchCursor<A>,
    initial: bool,
    batch: &mut Vec<SessionEvent>,
    has_structural: &mut bool,
) -> InspectStep {
    cursor.rx.mark_unchanged();
    let expected_epoch = (initial && cursor.req_epoch != 0).then_some(cursor.req_epoch);
    let watcher = cursor.guard.id;
    let cursor_seq = &mut cursor.cursor_seq;
    let mut step = InspectStep::default();
    cursor.guard.handle.slot.state.send_if_modified(|state| {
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

    use crate::agent::open_sessions::OpenSessions;
    use crate::agent::session_event::{SessionEventKind, TurnOutcome, WatchFrame};
    use crate::agent::session_handle::SessionHandle;
    use crate::agent::tool_retention::LAG_LIMIT_BYTES;

    use super::watch_frames;

    const CHUNK_BYTES: usize = 16 * 1024;

    #[derive(Clone)]
    struct WatchedSession {
        open_sessions: Arc<OpenSessions<()>>,
        handle: Arc<SessionHandle<()>>,
    }

    impl WatchedSession {
        fn idle() -> Self {
            let open_sessions: Arc<OpenSessions<()>> = Arc::default();
            let handle = open_sessions.open(Uuid::new_v4());
            Self {
                open_sessions,
                handle,
            }
        }

        fn running() -> Self {
            let session = Self::idle();
            session
                .handle
                .slot
                .start_run(Uuid::new_v4(), CancelToken::new());
            session
        }

        fn emit(&self, kind: SessionEventKind) {
            self.handle.slot.emit_at(Utc::now(), kind);
        }

        fn finish(&self) {
            self.handle.slot.finish_with_terminal(
                SessionEventKind::TurnDone,
                TurnOutcome::Done,
                Utc::now(),
            );
        }

        fn watch(&self, after_seq: u64, epoch: u64) -> impl Stream<Item = WatchFrame> + use<> {
            watch_frames(
                Arc::clone(&self.open_sessions),
                Arc::clone(&self.handle),
                after_seq,
                epoch,
            )
        }

        fn flood_past_lag_limit(&self) {
            let chunk = "x".repeat(64 * 1024);
            for _ in 0..LAG_LIMIT_BYTES / chunk.len() + 4 {
                self.emit(tool_chunk(&chunk));
            }
        }

        fn retained_tool_bytes(&self) -> usize {
            self.handle
                .slot
                .state
                .borrow()
                .events
                .iter()
                .map(|ev| match &ev.kind {
                    SessionEventKind::ToolCallUpdated { output_delta, .. } => output_delta.len(),
                    _ => 0,
                })
                .sum()
        }
    }

    fn tool_chunk(content: &str) -> SessionEventKind {
        SessionEventKind::ToolCallUpdated {
            call_id: "c1".to_owned(),
            output_delta: content.to_owned(),
        }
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

    fn lettered_chunks() -> Vec<String> {
        (b'a'..=b'h')
            .map(|letter| char::from(letter).to_string().repeat(CHUNK_BYTES))
            .collect()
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

    fn event_kinds(frames: &[WatchFrame]) -> Vec<Vec<SessionEventKind>> {
        frames
            .iter()
            .map(|frame| frame.events.iter().map(|ev| ev.kind.clone()).collect())
            .collect()
    }

    fn is_reset(frame: &WatchFrame) -> bool {
        frame.reset && frame.events.is_empty()
    }

    #[tokio::test]
    async fn a_watcher_that_reads_late_still_receives_every_tool_chunk() {
        let session = WatchedSession::running();
        let late = session.watch(0, 0);
        let chunks = lettered_chunks();
        for chunk in &chunks {
            session.emit(tool_chunk(chunk));
        }
        session.finish();

        let output = tool_output(&late.collect::<Vec<_>>().await);
        assert!(
            output == chunks.concat(),
            "late watcher received {} of {} bytes",
            output.len(),
            chunks.len() * CHUNK_BYTES
        );

        let replay = tool_output(&session.watch(0, 0).collect::<Vec<_>>().await);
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
        let session = WatchedSession::running();
        let mut stalled = Box::pin(session.watch(0, 0));
        session.emit(text_delta("before the tool"));
        session.flood_past_lag_limit();

        let retained = session.retained_tool_bytes();
        assert!(retained < 3 * 64 * 1024, "retained {retained} bytes");
        let frame = stalled.next().await;
        assert!(
            frame.as_ref().is_some_and(is_reset),
            "stalled watcher receives a reset frame"
        );

        session.emit(tool_chunk("after reset"));
        let frame = stalled.next().await;
        assert_eq!(
            frame.map(|frame| tool_output(&[frame])),
            Some("after reset".to_owned())
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_watcher_that_lags_while_coalescing_receives_a_reset_frame() {
        let session = WatchedSession::running();
        let mut coalescing = Box::pin(session.watch(0, 0));
        session.emit(text_delta("a"));
        assert!(
            futures::poll!(coalescing.next()).is_pending(),
            "watcher waits inside its coalescing window"
        );
        session.flood_past_lag_limit();

        let frame = coalescing.next().await;
        assert!(
            frame.as_ref().is_some_and(is_reset),
            "lag inside the coalescing window yields a reset frame"
        );
    }

    #[tokio::test]
    async fn resuming_inside_omitted_tool_output_resets_the_watcher() {
        let session = WatchedSession::running();
        let chunks = lettered_chunks();
        for chunk in &chunks {
            session.emit(tool_chunk(chunk));
        }
        session.finish();

        let inside: Vec<_> = session.watch(4, 0).collect().await;
        assert!(
            inside.first().is_some_and(is_reset),
            "resuming inside the omitted range resets"
        );

        let before: Vec<_> = session.watch(2, 0).collect().await;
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
        let session = WatchedSession::running();
        session.emit(tool_chunk("output"));
        session.finish();

        let frames: Vec<_> = session.watch(u64::MAX, 0).collect().await;
        assert!(
            frames.first().is_some_and(is_reset),
            "a cursor past the retained events resets: {frames:?}"
        );
    }

    #[tokio::test]
    async fn a_watch_with_nothing_to_replay_receives_one_reset_frame_with_the_last_outcome() {
        let never_ran: Vec<_> = WatchedSession::idle().watch(0, 0).collect().await;
        assert!(
            matches!(never_ran.as_slice(), [frame] if is_reset(frame) && frame.last_outcome.is_none()),
            "{never_ran:?}"
        );

        let session = WatchedSession::running();
        session.emit(text_delta("a"));
        session.finish();
        let caught_up: Vec<_> = session.watch(2, 0).collect().await;
        assert!(
            matches!(
                caught_up.as_slice(),
                [frame] if is_reset(frame) && frame.last_outcome == Some(TurnOutcome::Done)
            ),
            "{caught_up:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn deltas_inside_one_coalescing_window_arrive_merged_in_one_frame() {
        let session = WatchedSession::running();
        let producer = session.clone();
        let task = tokio::spawn(async move {
            time::sleep(Duration::from_millis(10)).await;
            producer.emit(tool_chunk(""));
            producer.emit(text_delta("a"));
            time::sleep(Duration::from_millis(10)).await;
            producer.emit(text_delta("b"));
            time::sleep(Duration::from_millis(90)).await;
            producer.emit(thinking_delta("t1"));
            time::sleep(Duration::from_millis(10)).await;
            producer.emit(thinking_delta("t2"));
            producer.emit(tool_chunk("o1"));
            producer.emit(tool_chunk("o2"));
            producer.finish();
        });

        let frames: Vec<_> = session.watch(0, 0).collect().await;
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
        let session = WatchedSession::running();
        session.emit(text_delta("a"));
        session.emit(text_delta("b"));
        session.finish();

        let frames: Vec<_> = session.watch(0, 0).collect().await;

        assert_eq!(
            event_kinds(&frames),
            [vec![text_delta("ab"), SessionEventKind::TurnDone]]
        );
    }

    #[tokio::test]
    async fn a_watch_resuming_a_stale_epoch_receives_one_reset_frame() {
        let session = WatchedSession::running();
        session.emit(text_delta("a"));
        session.finish();
        let epoch = session.handle.slot.state.borrow().epoch;

        let frames: Vec<_> = session.watch(0, epoch.wrapping_add(1)).collect().await;

        assert!(
            matches!(frames.as_slice(), [frame] if is_reset(frame)),
            "{frames:?}"
        );
    }

    #[tokio::test]
    async fn a_watch_opened_after_shutdown_ends_without_frames() {
        let session = WatchedSession::running();
        session.emit(text_delta("a"));
        session.open_sessions.shutdown.cancel();

        let frames: Vec<_> = session.watch(0, 0).collect().await;

        assert!(frames.is_empty(), "{frames:?}");
    }

    #[tokio::test]
    async fn shutdown_ends_a_watch_waiting_for_events_or_coalescing_them_without_a_frame() {
        for pending in [None, Some(text_delta("c"))] {
            let session = WatchedSession::running();
            let mut watch = Box::pin(session.watch(0, 0));
            if let Some(kind) = pending.clone() {
                session.emit(kind);
            }
            assert!(
                futures::poll!(watch.next()).is_pending(),
                "the watch waits with {pending:?} pending"
            );

            session.open_sessions.shutdown.cancel();

            assert_eq!(watch.next().await, None, "with {pending:?} pending");
        }
    }

    #[tokio::test]
    async fn deleting_the_session_ends_a_waiting_watch() {
        let session = WatchedSession::running();
        session.emit(text_delta("seen"));
        let mut watch = Box::pin(session.watch(1, 0));
        assert!(futures::poll!(watch.next()).is_pending());

        session.open_sessions.remove(session.handle.session_id);

        assert_eq!(watch.next().await, None);
    }

    #[tokio::test]
    async fn an_unwatched_run_is_held_until_a_watcher_that_received_it_leaves() {
        let WatchedSession {
            open_sessions,
            handle,
        } = WatchedSession::running();
        open_sessions.hold_unwatched_run(&handle);
        let held = Arc::downgrade(&handle);
        drop(handle);
        let watch = |epoch: u64| {
            held.upgrade()
                .map(|handle| watch_frames(Arc::clone(&open_sessions), handle, 0, epoch))
        };
        if let Some(handle) = held.upgrade() {
            let epoch = handle.slot.state.borrow().epoch;
            handle.slot.emit_at(Utc::now(), text_delta("a"));
            drop(handle);

            drop(watch(0));
            let stale = watch(epoch.wrapping_add(1)).map(Box::pin);
            if let Some(mut stale) = stale {
                assert!(stale.next().await.as_ref().is_some_and(is_reset));
            }
        }
        assert!(
            held.upgrade().is_some(),
            "neither watcher received an event of the run"
        );

        if let Some(mut watching) = watch(0).map(Box::pin) {
            assert!(watching.next().await.is_some_and(|frame| !frame.reset));
        }
        assert!(held.upgrade().is_none(), "its first watcher has left");
    }

    #[tokio::test]
    async fn deleting_the_session_frees_an_unwatched_run() {
        let WatchedSession {
            open_sessions,
            handle,
        } = WatchedSession::running();
        open_sessions.hold_unwatched_run(&handle);
        let held = Arc::downgrade(&handle);

        open_sessions.remove(handle.session_id);
        drop(handle);

        assert!(held.upgrade().is_none());
    }
}
