use std::sync::atomic::{AtomicUsize, Ordering};

use chrono::{DateTime, Utc};
use lemma_exec::tool::CancelToken;
use tokio::sync::watch;
use uuid::Uuid;

use crate::agent::send_input::{InputDisposition, QueueDelivery, SendInputResult};
use crate::agent::session_event::{SessionEventKind, TurnOutcome};
use crate::agent::slot_state::{NextTurn, QueuedTurn, SlotState};

#[derive(Debug)]
pub(crate) struct SessionSlot<A> {
    pub(crate) state: watch::Sender<SlotState<A>>,
    watchers: AtomicUsize,
}

impl<A> Default for SessionSlot<A> {
    fn default() -> Self {
        let (state, _) = watch::channel(SlotState::default());
        Self {
            state,
            watchers: AtomicUsize::new(0),
        }
    }
}

impl<A> SessionSlot<A> {
    pub(crate) fn is_running(&self) -> bool {
        self.state.borrow().running
    }

    pub(crate) fn watcher_count(&self) -> usize {
        self.watchers.load(Ordering::Acquire)
    }

    pub(crate) fn add_watcher(&self) {
        self.watchers.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn remove_watcher(&self) -> usize {
        let prev = self.watchers.fetch_sub(1, Ordering::AcqRel);
        let remaining = prev.saturating_sub(1);
        if remaining == 0 {
            self.sweep_if_expired(None);
        }
        remaining
    }

    pub(crate) async fn wait_idle(&self) {
        let mut rx = self.state.subscribe();
        while rx.borrow_and_update().running {
            if rx.changed().await.is_err() {
                break;
            }
        }
    }

    pub(crate) fn start_run(&self, user_message_id: Uuid, cancel: CancelToken) {
        self.state.send_modify(|state| {
            state.clear_events();
            state.steer.clear();
            state.follow_up.clear();
            state.queue_advertised = false;
            state.grace_expired = false;
            state.running = true;
            state.active_message_id = Some(user_message_id);
            state.cancel = cancel;
        });
    }

    pub(crate) fn try_enqueue(
        &self,
        turn: QueuedTurn<A>,
    ) -> Result<SendInputResult, QueuedTurn<A>> {
        if !self.state.borrow().running {
            return Err(turn);
        }
        let message_id = turn.user_message_id;
        let mut disposition = InputDisposition::QueuedFollowUp;
        self.state.send_modify(|state| {
            disposition = match turn.delivery {
                QueueDelivery::Steer => {
                    state.steer.push_back(turn);
                    InputDisposition::QueuedSteer
                }
                QueueDelivery::FollowUp => {
                    state.follow_up.push_back(turn);
                    InputDisposition::QueuedFollowUp
                }
            };
            let items = state.queue_snapshot();
            state.push_event(Utc::now(), SessionEventKind::QueueUpdated { items });
        });
        Ok(SendInputResult {
            message_id,
            disposition,
        })
    }

    pub(crate) fn emit_at(&self, at: DateTime<Utc>, kind: SessionEventKind) {
        self.state.send_modify(|state| state.push_event(at, kind));
    }

    pub(crate) fn take_steer(&self) -> Option<QueuedTurn<A>> {
        let mut popped = None;
        self.state.send_if_modified(|state| {
            popped = state.steer.pop_front();
            false
        });
        popped
    }

    pub(crate) fn activate_steered(&self, turn: &QueuedTurn<A>) {
        self.state
            .send_modify(|state| state.activate_next(turn, Utc::now()));
    }

    pub(crate) fn finish_step(&self) -> NextTurn<A> {
        let mut next = None;
        self.state.send_modify(|state| {
            let now = Utc::now();
            if let Some(steered) = state.steer.pop_front() {
                state.activate_next(&steered, now);
                next = Some(NextTurn::Continue(steered));
                return;
            }
            state.push_event(now, SessionEventKind::TurnDone);
            if let Some(follow) = state.follow_up.pop_front() {
                state.activate_next(&follow, now);
                next = Some(NextTurn::Continue(follow));
            } else {
                state.active_message_id = None;
                state.running = false;
                state.last_outcome = Some(TurnOutcome::Done);
                state.retention_gen = state.retention_gen.wrapping_add(1);
                next = Some(NextTurn::Finished {
                    retention_gen: state.retention_gen,
                });
            }
        });
        next.unwrap_or(NextTurn::Finished { retention_gen: 0 })
    }

    pub(crate) fn finish_with_terminal(
        &self,
        kind: SessionEventKind,
        outcome: TurnOutcome,
        at: DateTime<Utc>,
    ) -> u64 {
        let mut retention_gen = 0;
        self.state.send_modify(|state| {
            if state.queue_advertised || !state.steer.is_empty() || !state.follow_up.is_empty() {
                state.steer.clear();
                state.follow_up.clear();
                state.push_event(at, SessionEventKind::QueueUpdated { items: Vec::new() });
            }
            state.push_event(at, kind);
            state.active_message_id = None;
            state.running = false;
            state.last_outcome = Some(outcome);
            state.retention_gen = state.retention_gen.wrapping_add(1);
            retention_gen = state.retention_gen;
        });
        retention_gen
    }

    pub(crate) fn sweep_if_expired(&self, expected_gen: Option<u64>) {
        self.state.send_if_modified(|state| {
            if state.running {
                return false;
            }
            if let Some(target_gen) = expected_gen {
                if state.retention_gen != target_gen {
                    return false;
                }
                state.grace_expired = true;
            }
            if state.grace_expired && self.watcher_count() == 0 && !state.events.is_empty() {
                state.clear_events();
                return true;
            }
            false
        });
    }

    pub(crate) fn mark_deleted(&self) {
        self.state.send_modify(|state| {
            state.deleted = true;
            state.running = false;
            state.active_message_id = None;
            state.clear_events();
            state.steer.clear();
            state.follow_up.clear();
        });
    }

    pub(crate) fn abort(&self) {
        self.abort_with(false);
    }

    pub(crate) fn shutdown_immediate(&self) {
        self.abort_with(true);
    }

    fn abort_with(&self, immediate: bool) {
        self.state.send_if_modified(|state| {
            if !state.running {
                return false;
            }
            if immediate {
                state.cancel.cancel_immediate();
            } else {
                state.cancel.cancel();
            }
            if state.steer.is_empty() && state.follow_up.is_empty() {
                return false;
            }
            state.steer.clear();
            state.follow_up.clear();
            state.push_event(
                Utc::now(),
                SessionEventKind::QueueUpdated { items: Vec::new() },
            );
            true
        });
    }
}
