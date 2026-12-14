use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use dashmap::DashMap;
use futures::Stream;
use lemma_exec::tool::CancelToken;
use tokio::time;
use uuid::Uuid;

use crate::agent::session_event::{SessionStatusSnapshot, WatchFrame};
use crate::agent::session_handle::SessionHandle;
use crate::agent::session_watch;
use crate::agent::status_hub::StatusHub;

#[cfg(target_os = "android")]
const DEFAULT_TREE_BUDGET_BYTES: usize = 32 * 1024 * 1024;
#[cfg(not(target_os = "android"))]
const DEFAULT_TREE_BUDGET_BYTES: usize = 256 * 1024 * 1024;

const DEFAULT_GRACE_DURATION: Duration = Duration::from_secs(60);
const DEFAULT_COALESCE_WINDOW: Duration = Duration::from_millis(16);

#[derive(Debug)]
pub(crate) struct SessionRuns<A> {
    handles: DashMap<Uuid, Arc<SessionHandle<A>>>,
    touch_clock: AtomicU64,
    tree_budget_bytes: usize,
    pub(crate) grace_duration: Duration,
    pub(crate) coalesce_window: Duration,
    pub(crate) statuses: Arc<StatusHub>,
    pub(crate) shutdown: CancelToken,
}

impl<A> Default for SessionRuns<A> {
    fn default() -> Self {
        Self::with_limits(
            DEFAULT_TREE_BUDGET_BYTES,
            DEFAULT_GRACE_DURATION,
            DEFAULT_COALESCE_WINDOW,
        )
    }
}

impl<A> SessionRuns<A> {
    pub(crate) fn with_limits(
        tree_budget_bytes: usize,
        grace_duration: Duration,
        coalesce_window: Duration,
    ) -> Self {
        Self {
            handles: DashMap::new(),
            touch_clock: AtomicU64::new(1),
            tree_budget_bytes,
            grace_duration,
            coalesce_window,
            statuses: Arc::new(StatusHub::default()),
            shutdown: CancelToken::new(),
        }
    }

    fn next_tick(&self) -> u64 {
        self.touch_clock.fetch_add(1, Ordering::Relaxed)
    }
}

impl<A: Send + Sync + 'static> SessionRuns<A> {
    pub(crate) fn handle(&self, session_id: Uuid) -> Arc<SessionHandle<A>> {
        let tick = self.next_tick();
        let entry = self
            .handles
            .entry(session_id)
            .or_insert_with(|| Arc::new(SessionHandle::new(session_id, tick)));
        let handle = Arc::clone(entry.value());
        handle.touch(tick);
        handle
    }

    pub(crate) fn existing_handle(&self, session_id: Uuid) -> Option<Arc<SessionHandle<A>>> {
        self.handles.get(&session_id).map(|entry| {
            let handle = Arc::clone(entry.value());
            handle.touch(self.next_tick());
            handle
        })
    }

    pub(crate) fn watch_frames(
        self: &Arc<Self>,
        session_id: Uuid,
        after_seq: u64,
        req_epoch: u64,
        coalesce_window: Duration,
    ) -> impl Stream<Item = WatchFrame> + Send + 'static + use<A> {
        let handle = self.handle(session_id);
        let runs = Arc::clone(self);
        session_watch::watch_frames(
            Arc::clone(&handle.slot),
            after_seq,
            req_epoch,
            coalesce_window,
            self.shutdown.clone(),
            move || runs.evict_over_budget(),
        )
    }

    pub(crate) fn watch_statuses(
        &self,
    ) -> impl Stream<Item = Vec<SessionStatusSnapshot>> + Send + 'static + use<A> {
        self.statuses.subscribe(self.shutdown.clone())
    }

    pub(crate) fn abort(&self, session_id: Uuid) {
        if let Some(handle) = self.handles.get(&session_id) {
            handle.slot.abort();
        }
    }

    pub(crate) fn active_message_id(&self, session_id: Uuid) -> Option<Uuid> {
        self.handles
            .get(&session_id)
            .and_then(|h| h.slot.state.borrow().active_message_id)
    }

    pub(crate) fn remove(&self, session_id: Uuid) {
        if let Some((_, handle)) = self.handles.remove(&session_id) {
            handle.slot.mark_deleted();
        }
        self.statuses.remove(session_id);
    }

    pub(crate) fn schedule_post_run_cleanup(
        self: &Arc<Self>,
        session_id: Uuid,
        retention_gen: u64,
    ) {
        self.evict_over_budget();
        let grace = self.grace_duration;
        let runs = Arc::clone(self);
        tokio::spawn(async move {
            tokio::select! {
                () = runs.shutdown.cancelled() => return,
                () = time::sleep(grace) => {}
            }
            if let Some(handle) = runs.handles.get(&session_id) {
                handle.slot.sweep_if_expired(Some(retention_gen));
            }
            runs.evict_over_budget();
        });
    }

    pub(crate) fn evict_over_budget(&self) {
        let mut candidates: Vec<(u64, usize, Arc<SessionHandle<A>>)> = Vec::new();
        let mut total_bytes: usize = 0;
        for entry in &self.handles {
            let handle = entry.value();
            let bytes = handle.approx_bytes();
            if bytes > 0 {
                total_bytes = total_bytes.saturating_add(bytes);
                candidates.push((handle.last_touched(), bytes, Arc::clone(handle)));
            }
        }
        if total_bytes <= self.tree_budget_bytes {
            return;
        }
        candidates.sort_by_key(|(touched, _, _)| *touched);
        for (_, _, handle) in candidates {
            if total_bytes <= self.tree_budget_bytes {
                break;
            }
            let freed = handle.try_evict_idle();
            total_bytes = total_bytes.saturating_sub(freed);
        }
    }

    pub(crate) fn resident_tree_count(&self) -> usize {
        self.handles
            .iter()
            .filter(|e| e.value().approx_bytes() > 0)
            .count()
    }

    pub(crate) fn shutdown(&self) {
        self.shutdown.cancel_immediate();
        for entry in &self.handles {
            entry.value().slot.shutdown_immediate();
        }
    }

    pub(crate) async fn wait_all_idle(&self) {
        let handles: Vec<Arc<SessionHandle<A>>> =
            self.handles.iter().map(|e| Arc::clone(e.value())).collect();
        for handle in handles {
            handle.slot.wait_idle().await;
        }
    }
}
