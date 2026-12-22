use chrono::{DateTime, Utc};
use rand::RngExt;

use crate::agent::session_event::{SessionEvent, SessionEventKind};
use crate::agent::tool_retention::ToolRetention;

/// Largest epoch a client reading JSON numbers as doubles keeps exact.
const MAX_EPOCH: u64 = (1 << 53) - 1;

/// Events of the active or latest run, kept for watchers.
#[derive(Debug)]
pub(crate) struct EventBuffer {
    pub(crate) epoch: u64,
    pub(crate) base_seq: u64,
    pub(crate) next_seq: u64,
    pub(crate) events: Vec<SessionEvent>,
    retention: ToolRetention,
}

impl EventBuffer {
    pub(crate) fn new() -> Self {
        Self {
            epoch: rand::rng().random_range(1..=MAX_EPOCH),
            base_seq: 1,
            next_seq: 1,
            events: Vec::new(),
            retention: ToolRetention::default(),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.base_seq = self.next_seq;
        self.events.clear();
        self.retention.clear();
    }

    pub(crate) fn push(&mut self, occurred_at: DateTime<Utc>, kind: SessionEventKind) {
        if let SessionEventKind::ToolCallUpdated {
            call_id,
            output_delta,
        } = &kind
        {
            let idx = self.events.len();
            self.retention.track(
                &mut self.events,
                self.base_seq,
                call_id,
                output_delta.len(),
                idx,
            );
        }
        let seq = self.next_seq;
        self.next_seq += 1;
        self.events.push(SessionEvent {
            seq,
            occurred_at,
            kind,
        });
    }

    pub(crate) fn register_watcher(&mut self, after_seq: u64) -> u64 {
        self.retention.register(self.base_seq, after_seq)
    }

    pub(crate) fn record_consumed(&mut self, watcher: u64, seq: u64) {
        self.retention
            .record(&mut self.events, self.base_seq, watcher, seq);
    }

    pub(crate) fn unregister_watcher(&mut self, watcher: u64) {
        self.retention
            .unregister(&mut self.events, self.base_seq, watcher);
    }

    pub(crate) fn is_lagging(&self, watcher: u64) -> bool {
        self.retention.is_lagging(watcher)
    }
}
