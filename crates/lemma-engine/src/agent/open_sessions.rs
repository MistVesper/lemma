use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use lemma_session::{SessionError, SessionService};
use lemma_workspace::CancelToken;
use uuid::Uuid;

use crate::agent::session_handle::SessionHandle;
use crate::agent::session_table::SessionTable;

/// The sessions in memory.
///
/// Runs, watchers, and calls each hold a session's handle, and dropping the last one frees
/// its tree, log writer, and events. A run nobody has watched is held here until the first
/// watcher that received its events leaves, or the session is deleted.
#[derive(Debug)]
pub(crate) struct OpenSessions {
    sessions: SessionService,
    entries: Mutex<HashMap<Uuid, OpenSession>>,
    pub(crate) table: Arc<SessionTable>,
    pub(crate) shutdown: CancelToken,
}

#[derive(Debug)]
struct OpenSession {
    handle: Weak<SessionHandle>,
    unwatched_run: Option<Arc<SessionHandle>>,
}

impl OpenSessions {
    pub(crate) fn new(sessions: SessionService) -> Self {
        Self {
            table: Arc::new(SessionTable::new(&sessions)),
            sessions,
            entries: Mutex::default(),
            shutdown: CancelToken::new(),
        }
    }

    /// The handle of `session_id`, shared with everyone who already holds it. The list is read
    /// after the lookup, so that a session deleted in between gets no new handle.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when no such session is listed.
    pub(crate) fn open(&self, session_id: Uuid) -> Result<Arc<SessionHandle>, SessionError> {
        let mut entries = self.entries();
        let open = entries
            .get(&session_id)
            .and_then(|entry| entry.handle.upgrade());
        self.sessions
            .find(session_id)
            .ok_or(SessionError::NotFound)?;
        if let Some(handle) = open {
            return Ok(handle);
        }
        entries.retain(|_, entry| entry.handle.strong_count() > 0);
        let handle = Arc::new(SessionHandle::new(
            session_id,
            self.sessions.clone(),
            Arc::clone(&self.table),
        ));
        let entry = OpenSession {
            handle: Arc::downgrade(&handle),
            unwatched_run: None,
        };
        entries.insert(session_id, entry);
        Ok(handle)
    }

    /// The handle of `session_id` when the session is in memory.
    pub(crate) fn find(&self, session_id: Uuid) -> Option<Arc<SessionHandle>> {
        self.entries().get(&session_id)?.handle.upgrade()
    }

    /// Holds `handle`, whose run is starting, until the first watcher of the run leaves.
    pub(crate) fn hold_unwatched_run(&self, handle: &Arc<SessionHandle>) {
        self.entries()
            .entry(handle.session_id)
            .and_modify(|entry| entry.unwatched_run = Some(Arc::clone(handle)));
    }

    /// Stops holding the run of `session_id` once a watcher that received its events leaves
    /// or the session is deleted.
    pub(crate) fn release_run(&self, session_id: Uuid) {
        let held = self
            .entries()
            .get_mut(&session_id)
            .and_then(|entry| entry.unwatched_run.take());
        drop(held);
    }

    pub(crate) async fn wait_all_idle(&self) {
        let handles: Vec<_> = self
            .entries()
            .values()
            .filter_map(|entry| entry.handle.upgrade())
            .collect();
        for handle in handles {
            handle.wait_idle().await;
        }
    }

    fn entries(&self) -> MutexGuard<'_, HashMap<Uuid, OpenSession>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
