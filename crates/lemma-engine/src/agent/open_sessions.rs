use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use lemma_exec::tool::CancelToken;
use uuid::Uuid;

use crate::agent::session_handle::SessionHandle;
use crate::agent::status_hub::StatusHub;

/// The sessions in memory.
///
/// Runs, watchers, and calls each hold a session's handle, and dropping the last one frees
/// its tree, log file, and events. A run nobody has watched is held here until the first
/// watcher that received its events leaves, or the session is deleted.
#[derive(Debug)]
pub(crate) struct OpenSessions<A> {
    entries: Mutex<HashMap<Uuid, OpenSession<A>>>,
    pub(crate) statuses: Arc<StatusHub>,
    pub(crate) shutdown: CancelToken,
}

#[derive(Debug)]
struct OpenSession<A> {
    handle: Weak<SessionHandle<A>>,
    unwatched_run: Option<Arc<SessionHandle<A>>>,
}

impl<A> Default for OpenSessions<A> {
    fn default() -> Self {
        Self {
            entries: Mutex::default(),
            statuses: Arc::default(),
            shutdown: CancelToken::new(),
        }
    }
}

impl<A> OpenSessions<A> {
    /// The handle of `session_id`, shared with everyone who already holds it.
    pub(crate) fn open(&self, session_id: Uuid) -> Arc<SessionHandle<A>> {
        let mut entries = self.entries();
        if let Some(handle) = entries
            .get(&session_id)
            .and_then(|entry| entry.handle.upgrade())
        {
            return handle;
        }
        entries.retain(|_, entry| entry.handle.strong_count() > 0);
        let last_outcome = self.statuses.last_outcome(session_id);
        let handle = Arc::new(SessionHandle::new(session_id, last_outcome));
        entries.insert(
            session_id,
            OpenSession {
                handle: Arc::downgrade(&handle),
                unwatched_run: None,
            },
        );
        handle
    }

    /// Holds `handle`, whose run is starting, until the first watcher of the run leaves.
    pub(crate) fn hold_unwatched_run(&self, handle: &Arc<SessionHandle<A>>) {
        if let Some(entry) = self.entries().get_mut(&handle.session_id) {
            entry.unwatched_run = Some(Arc::clone(handle));
        }
    }

    /// Stops holding the run of `session_id` once a watcher that received its events leaves.
    pub(crate) fn release_watched_run(&self, session_id: Uuid) {
        let held = self
            .entries()
            .get_mut(&session_id)
            .and_then(|entry| entry.unwatched_run.take());
        drop(held);
    }

    pub(crate) fn abort(&self, session_id: Uuid) {
        if let Some(handle) = self.find(session_id) {
            handle.slot.abort();
        }
    }

    pub(crate) fn active_message_id(&self, session_id: Uuid) -> Option<Uuid> {
        self.find(session_id)
            .and_then(|handle| handle.slot.state.borrow().active_message_id)
    }

    pub(crate) fn remove(&self, session_id: Uuid) {
        let removed = self.entries().remove(&session_id);
        if let Some(handle) = removed.and_then(|entry| entry.handle.upgrade()) {
            handle.slot.mark_deleted();
        }
        self.statuses.remove(session_id);
    }

    pub(crate) fn shutdown(&self) {
        self.shutdown.cancel_immediate();
        for handle in self.handles() {
            handle.slot.shutdown_immediate();
        }
    }

    pub(crate) async fn wait_all_idle(&self) {
        for handle in self.handles() {
            handle.slot.wait_idle().await;
        }
    }

    fn find(&self, session_id: Uuid) -> Option<Arc<SessionHandle<A>>> {
        self.entries().get(&session_id)?.handle.upgrade()
    }

    fn handles(&self) -> Vec<Arc<SessionHandle<A>>> {
        self.entries()
            .values()
            .filter_map(|entry| entry.handle.upgrade())
            .collect()
    }

    fn entries(&self) -> MutexGuard<'_, HashMap<Uuid, OpenSession<A>>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
