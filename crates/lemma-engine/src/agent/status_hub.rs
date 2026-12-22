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
    latest: Arc<Mutex<HashMap<Uuid, SessionStatusSnapshot>>>,
    tx: broadcast::Sender<Vec<SessionStatusSnapshot>>,
}

impl Default for StatusHub {
    fn default() -> Self {
        let (tx, _) = broadcast::channel(256);
        Self {
            latest: Arc::new(Mutex::new(HashMap::new())),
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

    /// The last published status of `session_id`; `None` when it has not run since startup.
    pub(crate) fn latest(&self, session_id: Uuid) -> Option<SessionStatusSnapshot> {
        let latest = self.latest.lock().unwrap_or_else(PoisonError::into_inner);
        latest.get(&session_id).cloned()
    }

    pub(crate) fn active_message_id(&self, session_id: Uuid) -> Option<Uuid> {
        self.latest(session_id)?.active_message_id
    }

    /// Forgets the status of `session_id` and tells subscribers that nothing runs on it.
    pub(crate) fn clear(&self, session_id: Uuid) {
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

    pub(crate) fn subscribe(
        self: &Arc<Self>,
        shutdown: CancelToken,
    ) -> impl Stream<Item = Vec<SessionStatusSnapshot>> + Send + 'static + use<> {
        let rx = self.tx.subscribe();
        let latest = Arc::clone(&self.latest);
        let initial = snapshot_latest(&latest);
        stream::unfold(
            (rx, Some(initial), latest, shutdown),
            |(mut rx, mut pending, latest, shutdown)| async move {
                if shutdown.is_cancelled() {
                    return None;
                }
                if let Some(first) = pending.take()
                    && !first.is_empty()
                {
                    return Some((first, (rx, None, latest, shutdown)));
                }
                loop {
                    let received = tokio::select! {
                        biased;
                        () = shutdown.cancelled() => return None,
                        msg = rx.recv() => msg,
                    };
                    match received {
                        Ok(changed) => return Some((changed, (rx, None, latest, shutdown))),
                        Err(RecvError::Lagged(_)) => {
                            let full = snapshot_latest(&latest);
                            if !full.is_empty() {
                                return Some((full, (rx, None, latest, shutdown)));
                            }
                        }
                        Err(RecvError::Closed) => return None,
                    }
                }
            },
        )
    }
}

fn snapshot_latest(
    latest: &Mutex<HashMap<Uuid, SessionStatusSnapshot>>,
) -> Vec<SessionStatusSnapshot> {
    let mut items: Vec<_> = latest
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .values()
        .cloned()
        .collect();
    items.sort_by_key(|s| s.session_id);
    items
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use chrono::Utc;
    use futures::StreamExt;
    use lemma_exec::tool::CancelToken;
    use uuid::Uuid;

    use crate::agent::session_event::SessionStatusSnapshot;

    use super::StatusHub;

    #[tokio::test]
    async fn status_hub_delivers_initial_snapshot_lagged_recovery_and_closed_shutdown() {
        let hub = Arc::new(StatusHub::default());
        let s1 = Uuid::new_v4();
        let s2 = Uuid::new_v4();
        let snap1 = SessionStatusSnapshot {
            session_id: s1,
            active_message_id: None,
            last_outcome: None,
            updated_at: Utc::now(),
        };
        let snap2 = SessionStatusSnapshot {
            session_id: s2,
            active_message_id: None,
            last_outcome: None,
            updated_at: Utc::now(),
        };
        hub.publish(snap1.clone());
        hub.publish(snap2);

        let pre_cancelled = CancelToken::new();
        pre_cancelled.cancel();
        let mut closed_stream = Box::pin(hub.subscribe(pre_cancelled));
        assert!(closed_stream.next().await.is_none());

        let shutdown = CancelToken::new();
        let mut stream = Box::pin(hub.subscribe(shutdown));
        let first = stream.next().await;
        assert_eq!(first.as_ref().map(Vec::len), Some(2));

        for _ in 0..300 {
            hub.publish(snap1.clone());
        }
        let recovered = stream.next().await;
        assert_eq!(recovered.as_ref().map(Vec::len), Some(2));

        for _ in 0..300 {
            hub.publish(snap1.clone());
        }
        hub.clear(s1);
        hub.clear(s2);
        hub.clear(s2);
        let after_empty_lag = stream.next().await;
        assert_eq!(after_empty_lag.as_ref().map(Vec::len), Some(1));

        drop(hub);
        while stream.next().await.is_some() {}
    }
}
