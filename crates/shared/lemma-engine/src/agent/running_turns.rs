use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures::{Stream, stream};
use tokio::sync::watch;
use uuid::Uuid;

use crate::agent::TurnEvent;
use crate::tool::CancelToken;

/// The turn of each busy session, keyed by session id.
#[derive(Debug, Default)]
pub(crate) struct RunningTurns(Mutex<HashMap<Uuid, Turn>>);

#[derive(Debug)]
struct Turn {
    /// The user message that started the turn.
    message_id: Uuid,
    /// The cancel token and event log, set once the turn has started up.
    live: Option<(CancelToken, watch::Receiver<Vec<TurnEvent>>)>,
}

/// A session's turn from startup to its end; dropping it frees the session.
pub(crate) struct SessionClaim {
    running: Arc<RunningTurns>,
    session_id: Uuid,
    message_id: Uuid,
    log: watch::Sender<Vec<TurnEvent>>,
}

impl RunningTurns {
    /// Claims `session_id` for the turn of `message_id`, or `None` when another turn holds it.
    pub(crate) fn claim(self: &Arc<Self>, session_id: Uuid, message_id: Uuid) -> Option<SessionClaim> {
        let mut turns = self.turns();
        if turns.contains_key(&session_id) {
            return None;
        }
        turns.insert(session_id, Turn { message_id, live: None });
        Some(SessionClaim { running: Arc::clone(self), session_id, message_id, log: watch::Sender::new(Vec::new()) })
    }

    pub(crate) fn active_turn(&self, session_id: Uuid) -> Option<Uuid> {
        self.turns().get(&session_id).map(|turn| turn.message_id)
    }

    /// Replays the events of the started turn of `message_id` from `offset`, then follows it.
    pub(crate) fn resume(
        &self,
        message_id: Uuid,
        offset: usize,
    ) -> Option<impl Stream<Item = TurnEvent> + Send + 'static + use<>> {
        Some(follow(self.live(message_id)?.1, offset))
    }

    pub(crate) fn abort(&self, message_id: Uuid) {
        if let Some((cancel, _)) = self.live(message_id) {
            cancel.cancel();
        }
    }

    fn live(&self, message_id: Uuid) -> Option<(CancelToken, watch::Receiver<Vec<TurnEvent>>)> {
        self.turns().values().find(|turn| turn.message_id == message_id)?.live.clone()
    }

    fn turns(&self) -> MutexGuard<'_, HashMap<Uuid, Turn>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl SessionClaim {
    /// Makes the turn resumable and abortable, and returns a stream that follows it from its first event.
    pub(crate) fn start(&self, cancel: CancelToken) -> impl Stream<Item = TurnEvent> + Send + 'static + use<> {
        let log = self.log.subscribe();
        let turn = Turn { message_id: self.message_id, live: Some((cancel, log.clone())) };
        self.running.turns().insert(self.session_id, turn);
        follow(log, 0)
    }

    pub(crate) fn push(&self, event: TurnEvent) {
        self.log.send_modify(|events| events.push(event));
    }
}

impl Drop for SessionClaim {
    fn drop(&mut self) {
        self.running.turns().remove(&self.session_id);
    }
}

/// The events of `log` from `offset` on, ending once its sender is gone.
fn follow(log: watch::Receiver<Vec<TurnEvent>>, offset: usize) -> impl Stream<Item = TurnEvent> + Send + 'static {
    stream::unfold((log, offset), |(mut log, next)| async move {
        loop {
            let event = log.borrow_and_update().get(next).cloned();
            if let Some(event) = event {
                return Some((event, (log, next + 1)));
            }
            log.changed().await.ok()?;
        }
    })
}
