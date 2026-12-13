use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use chrono::Utc;
use futures::{Stream, stream};
use lemma_exec::tool::CancelToken;
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::RecvError;
use uuid::Uuid;

use crate::agent::session_event::SessionStatusSnapshot;

#[derive(Debug)]
pub(crate) struct StatusHub {
    latest: Mutex<HashMap<Uuid, SessionStatusSnapshot>>,
    tx: broadcast::Sender<Vec<SessionStatusSnapshot>>,
}

impl Default for StatusHub {
    fn default() -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            latest: Mutex::new(HashMap::new()),
            tx,
        }
    }
}

impl StatusHub {
    pub(crate) fn publish(&self, snapshot: SessionStatusSnapshot) {
        self.latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(snapshot.session_id, snapshot.clone());
        let _ = self.tx.send(vec![snapshot]);
    }

    pub(crate) fn remove(&self, session_id: Uuid) {
        self.latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&session_id);
        let cleared = SessionStatusSnapshot {
            session_id,
            active_message_id: None,
            last_outcome: None,
            updated_at: Utc::now(),
        };
        let _ = self.tx.send(vec![cleared]);
    }

    fn snapshot_all(&self) -> Vec<SessionStatusSnapshot> {
        let mut items: Vec<_> = self
            .latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        items.sort_by_key(|s| s.session_id);
        items
    }

    pub(crate) fn subscribe(
        self: &Arc<Self>,
        shutdown: CancelToken,
    ) -> impl Stream<Item = Vec<SessionStatusSnapshot>> + Send + 'static + use<> {
        let rx = self.tx.subscribe();
        let initial = self.snapshot_all();
        let hub = Arc::clone(self);
        stream::unfold(
            (rx, Some(initial), hub, shutdown),
            |(mut rx, mut pending, hub, shutdown)| async move {
                if shutdown.is_cancelled() {
                    return None;
                }
                if let Some(first) = pending.take()
                    && !first.is_empty()
                {
                    return Some((first, (rx, None, hub, shutdown)));
                }
                loop {
                    let received = tokio::select! {
                        biased;
                        () = shutdown.cancelled() => return None,
                        msg = rx.recv() => msg,
                    };
                    match received {
                        Ok(changed) if !changed.is_empty() => {
                            return Some((changed, (rx, None, hub, shutdown)));
                        }
                        Ok(_) => {}
                        Err(RecvError::Lagged(_)) => {
                            let full = hub.snapshot_all();
                            if !full.is_empty() {
                                return Some((full, (rx, None, hub, shutdown)));
                            }
                        }
                        Err(RecvError::Closed) => return None,
                    }
                }
            },
        )
    }
}
