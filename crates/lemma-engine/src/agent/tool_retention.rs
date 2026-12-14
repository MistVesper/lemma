use std::collections::{HashMap, VecDeque};

use crate::agent::session_event::{SessionEvent, SessionEventKind};

const RETAIN_HALF_BYTES: usize = 32 * 1024;
pub(crate) const LAG_LIMIT_BYTES: usize = 4 * 1024 * 1024;

#[derive(Debug, Default)]
pub(crate) struct ToolRetention {
    windows: HashMap<String, OutputWindow>,
    pending_bytes: usize,
    watchers: HashMap<u64, WatcherCursor>,
    next_watcher: u64,
}

#[derive(Debug, Default)]
struct OutputWindow {
    head_bytes: usize,
    tail: VecDeque<(usize, usize)>,
    tail_bytes: usize,
    pending: VecDeque<(usize, usize)>,
    omitted_bytes: usize,
    omitted: Option<(usize, usize)>,
}

#[derive(Debug)]
struct WatcherCursor {
    consumed: u64,
    lagging: bool,
}

impl ToolRetention {
    pub(crate) fn clear(&mut self) {
        self.windows.clear();
        self.pending_bytes = 0;
    }

    pub(crate) fn register(&mut self, base_seq: u64, after_seq: u64) -> u64 {
        let id = self.next_watcher;
        self.next_watcher += 1;
        let lagging = self
            .windows
            .values()
            .any(|window| window.omits_after(base_seq, after_seq));
        self.watchers.insert(
            id,
            WatcherCursor {
                consumed: after_seq,
                lagging,
            },
        );
        id
    }

    pub(crate) fn is_lagging(&self, id: u64) -> bool {
        self.watchers
            .get(&id)
            .is_some_and(|watcher| watcher.lagging)
    }

    pub(crate) fn record(
        &mut self,
        events: &mut [SessionEvent],
        base_seq: u64,
        id: u64,
        consumed: u64,
    ) {
        if let Some(watcher) = self.watchers.get_mut(&id) {
            watcher.consumed = consumed;
            watcher.lagging = false;
        }
        self.evict(events, base_seq);
    }

    pub(crate) fn unregister(&mut self, events: &mut [SessionEvent], base_seq: u64, id: u64) {
        self.watchers.remove(&id);
        self.evict(events, base_seq);
    }

    pub(crate) fn track(
        &mut self,
        events: &mut [SessionEvent],
        base_seq: u64,
        call_id: &str,
        bytes: usize,
        idx: usize,
    ) {
        let window = self.windows.entry(call_id.to_owned()).or_default();
        if window.head_bytes < RETAIN_HALF_BYTES {
            window.head_bytes += bytes;
            return;
        }
        window.tail.push_back((idx, bytes));
        window.tail_bytes += bytes;
        while window.tail.len() > 1
            && window.tail_bytes - window.tail[0].1 >= RETAIN_HALF_BYTES
            && let Some(entry) = window.tail.pop_front()
        {
            window.tail_bytes -= entry.1;
            window.pending.push_back(entry);
            self.pending_bytes += entry.1;
        }
        self.evict(events, base_seq);
        while self.pending_bytes > LAG_LIMIT_BYTES && self.mark_slowest_lagging() {
            self.evict(events, base_seq);
        }
    }

    fn mark_slowest_lagging(&mut self) -> bool {
        let slowest = self
            .watchers
            .values_mut()
            .filter(|watcher| !watcher.lagging)
            .min_by_key(|watcher| watcher.consumed);
        let Some(watcher) = slowest else {
            return false;
        };
        watcher.lagging = true;
        true
    }

    fn evict(&mut self, events: &mut [SessionEvent], base_seq: u64) {
        let consumed_by_all = self
            .watchers
            .values()
            .filter(|watcher| !watcher.lagging)
            .map(|watcher| watcher.consumed)
            .min();
        for window in self.windows.values_mut() {
            while let Some(&(idx, bytes)) = window.pending.front() {
                if consumed_by_all.is_some_and(|consumed| seq_at(base_seq, idx) > consumed) {
                    break;
                }
                window.pending.pop_front();
                self.pending_bytes -= bytes;
                window.omit(events, idx, bytes);
            }
        }
    }
}

impl OutputWindow {
    fn omits_after(&self, base_seq: u64, after_seq: u64) -> bool {
        self.omitted.is_some_and(|(marker, last)| {
            seq_at(base_seq, marker) <= after_seq && after_seq < seq_at(base_seq, last)
        })
    }

    fn omit(&mut self, events: &mut [SessionEvent], idx: usize, bytes: usize) {
        self.omitted_bytes += bytes;
        let marker = match &mut self.omitted {
            Some((marker, last)) => {
                *last = idx;
                if let Some(event) = events.get_mut(idx) {
                    event.kind = SessionEventKind::ToolCallUpdated {
                        call_id: String::new(),
                        output_delta: String::new(),
                    };
                }
                *marker
            }
            None => {
                self.omitted = Some((idx, idx));
                idx
            }
        };
        if let Some(SessionEventKind::ToolCallUpdated { output_delta, .. }) =
            events.get_mut(marker).map(|event| &mut event.kind)
        {
            *output_delta = format!("\n[{} bytes omitted]\n", self.omitted_bytes);
        }
    }
}

fn seq_at(base_seq: u64, idx: usize) -> u64 {
    base_seq + idx as u64
}
