use std::sync::Arc;

use dashmap::DashMap;
use futures::{Stream, stream};
use tokio::sync::watch;
use uuid::Uuid;

use crate::session_event::SessionEvent;
use crate::session_slot::{SessionSlot, SlotState};

#[derive(Debug)]
pub(crate) struct SessionRuns<A> {
    slots: DashMap<Uuid, Arc<SessionSlot<A>>>,
}

impl<A> Default for SessionRuns<A> {
    fn default() -> Self {
        Self {
            slots: DashMap::new(),
        }
    }
}

impl<A: Send + Sync + 'static> SessionRuns<A> {
    pub(crate) fn slot(&self, session_id: Uuid) -> Arc<SessionSlot<A>> {
        Arc::clone(
            self.slots
                .entry(session_id)
                .or_insert_with(|| Arc::new(SessionSlot::default()))
                .value(),
        )
    }

    pub(crate) fn watch(
        &self,
        session_id: Uuid,
        after_seq: u64,
    ) -> impl Stream<Item = SessionEvent> + Send + 'static + use<A> {
        let rx = self
            .slots
            .get(&session_id)
            .map(|slot| slot.state.subscribe());
        follow(rx, after_seq)
    }

    pub(crate) fn abort(&self, session_id: Uuid) {
        if let Some(slot) = self.slots.get(&session_id) {
            slot.abort();
        }
    }

    pub(crate) fn active_message_id(&self, session_id: Uuid) -> Option<Uuid> {
        self.slots
            .get(&session_id)
            .and_then(|slot| slot.state.borrow().active_message_id)
    }

    pub(crate) fn remove(&self, session_id: Uuid) {
        self.slots.remove(&session_id);
    }
}

fn follow<A: Send + Sync + 'static>(
    rx: Option<watch::Receiver<SlotState<A>>>,
    after_seq: u64,
) -> impl Stream<Item = SessionEvent> + Send + 'static {
    stream::unfold((rx, after_seq), |(rx, cursor_seq)| async move {
        let mut rx = rx?;
        loop {
            let (next_event, running) = {
                let state = rx.borrow_and_update();
                let event = state.events.iter().find(|ev| ev.seq > cursor_seq).cloned();
                (event, state.running)
            };
            if let Some(event) = next_event {
                let next_seq = event.seq;
                return Some((event, (Some(rx), next_seq)));
            }
            if !running {
                return None;
            }
            rx.changed().await.ok()?;
        }
    })
}
