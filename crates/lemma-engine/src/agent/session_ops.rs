use std::fmt::Debug;
use std::path::Path;
use std::sync::Arc;

use futures::Stream;
use lemma_core::Connector;
use lemma_exec::adapter::HttpTransport;
use lemma_store::session::{Message as StoredMessage, Session, SessionError};
use uuid::Uuid;

use crate::agent::agent_error::AgentError;
use crate::agent::detached::detached;
use crate::agent::service::Agent;
use crate::agent::session_event::{SessionStatusSnapshot, WatchFrame};
use crate::agent::session_tree::SessionTree;
use crate::agent::session_watch;

impl<C: Connector, T: HttpTransport + Debug> Agent<C, T> {
    /// Lists all sessions in most-recently-updated order.
    #[must_use]
    pub fn list_sessions(&self) -> Vec<Session> {
        self.sessions.list_sessions()
    }

    /// Creates a new session.
    ///
    /// # Errors
    ///
    /// [`SessionError::DirectoryNotFound`] or [`SessionError::Store`] on failure.
    pub async fn create_session(&self, directory: Option<&Path>) -> Result<Session, SessionError> {
        let (sessions, directory) = (self.sessions.clone(), directory.map(Path::to_owned));
        detached(async move { sessions.create(directory.as_deref()).await }).await
    }

    /// Reads the unsent composer text of `session_id`, or of the session not
    /// created yet when `None`.
    pub async fn draft(&self, session_id: Option<Uuid>) -> String {
        self.sessions.draft(session_id).await
    }

    /// Stores `text` as the draft of `session_id`, or of the session not
    /// created yet when `None`, deleting it when `text` is empty. A session's draft is
    /// stored under its session lock, so a session being deleted cannot gain a new one.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when storing text for an absent session, or
    /// [`SessionError::Store`] when writing the drafts fails.
    pub async fn set_draft(
        &self,
        session_id: Option<Uuid>,
        text: &str,
    ) -> Result<(), SessionError> {
        let Some(session) = session_id.and_then(|id| self.sessions.find(id)) else {
            return self.sessions.set_draft(session_id, text).await;
        };
        let handle = self.open_sessions.open(session.id);
        let _state = handle.lock_tree().await;
        self.sessions.set_draft(session_id, text).await
    }

    /// Reads the complete message tree of `session_id`, from its log unless the session is
    /// in memory.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] or [`SessionError::Store`] on failure.
    pub async fn list_messages(&self, session_id: Uuid) -> Result<SessionTree, SessionError> {
        let handle = self.open_sessions.open(session_id);
        let sessions = self.sessions.clone();
        detached(async move { handle.list_messages(&sessions).await }).await
    }

    /// Renames `session_id` through its coordinated handle.
    ///
    /// # Errors
    ///
    /// [`SessionError`] when validation, lookup, or storage fails.
    pub async fn rename_session(&self, id: Uuid, title: &str) -> Result<Session, SessionError> {
        let handle = self.open_sessions.open(id);
        let (sessions, title) = (self.sessions.clone(), title.to_owned());
        detached(async move { handle.rename(&sessions, &title).await }).await
    }

    /// Switches the active branch leaf of `session_id` while idle.
    ///
    /// # Errors
    ///
    /// [`AgentError::SessionBusy`] when running, or [`AgentError`] mapped from [`SessionError`].
    pub async fn set_session_leaf(
        &self,
        session_id: Uuid,
        leaf_id: Option<Uuid>,
    ) -> Result<Session, AgentError> {
        let handle = self.open_sessions.open(session_id);
        let sessions = self.sessions.clone();
        detached(async move {
            let updated = handle.set_leaf(&sessions, leaf_id).await?;
            updated.ok_or(AgentError::SessionBusy)
        })
        .await
    }

    /// Sets or clears a branch label on `message_id`.
    ///
    /// # Errors
    ///
    /// [`SessionError`] when the session or message is missing or storage fails.
    pub async fn set_message_label(
        &self,
        session_id: Uuid,
        message_id: Uuid,
        label: &str,
    ) -> Result<StoredMessage, SessionError> {
        let handle = self.open_sessions.open(session_id);
        let (sessions, label) = (self.sessions.clone(), label.to_owned());
        detached(async move {
            handle
                .set_message_label(&sessions, message_id, &label)
                .await
        })
        .await
    }

    /// Aborts any active run, waits for it to settle outside the tree lock, closes the
    /// session's tree and log, and deletes its files with [`SessionService::delete`](lemma_store::session::SessionService::delete).
    ///
    /// A failed deletion leaves the session listed and usable, and calling this again
    /// finishes the job.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when missing or [`SessionError::Store`] on I/O failure.
    pub async fn delete_session(&self, session_id: Uuid) -> Result<(), SessionError> {
        self.sessions
            .find(session_id)
            .ok_or(SessionError::NotFound)?;
        let sessions = self.sessions.clone();
        let open_sessions = Arc::clone(&self.open_sessions);
        detached(async move {
            let handle = open_sessions.open(session_id);
            handle.slot.abort();
            handle.slot.wait_idle().await;
            let mut state = handle.lock_tree().await;
            state.loaded = None;
            sessions.delete(session_id).await?;
            state.deleted = true;
            open_sessions.remove(session_id);
            Ok(())
        })
        .await
    }

    /// Streams reader-coalesced [`WatchFrame`] batches for `session_id`.
    ///
    /// Each tool call keeps the first and last 32 KiB of its streamed output; the middle collapses
    /// into one `[N bytes omitted]` update after every live watcher has read it.
    /// A session with nothing to replay gets one `reset` frame and the watch ends.
    ///
    /// # Errors
    ///
    /// [`AgentError::SessionNotFound`] when `session_id` does not exist.
    pub fn watch_session_frames(
        &self,
        session_id: Uuid,
        after_seq: u64,
        epoch: u64,
    ) -> Result<impl Stream<Item = WatchFrame> + Send + 'static + use<C, T>, AgentError> {
        self.ensure_session_exists(session_id)?;
        Ok(session_watch::watch_frames(
            Arc::clone(&self.open_sessions),
            self.open_sessions.open(session_id),
            after_seq,
            epoch,
        ))
    }

    /// Subscribes to global session running/outcome changes across all sessions.
    pub fn watch_session_statuses(
        &self,
    ) -> impl Stream<Item = Vec<SessionStatusSnapshot>> + Send + 'static + use<C, T> {
        self.open_sessions
            .statuses
            .subscribe(self.open_sessions.shutdown.clone())
    }

    /// Clears pending queues and cancels any active run on `session_id`.
    pub fn abort_session(&self, session_id: Uuid) {
        self.open_sessions.abort(session_id);
    }

    /// User message ID of the turn currently running on `session_id`, if any.
    #[must_use]
    pub fn active_message_id(&self, session_id: Uuid) -> Option<Uuid> {
        self.open_sessions.active_message_id(session_id)
    }

    /// Triggers global engine shutdown, closing all active watch streams and aborting runs.
    pub fn shutdown(&self) {
        self.open_sessions.shutdown();
    }

    pub(crate) async fn wait_all_idle(&self) {
        self.open_sessions.wait_all_idle().await;
    }

    fn ensure_session_exists(&self, session_id: Uuid) -> Result<(), AgentError> {
        self.sessions
            .find(session_id)
            .map(|_| ())
            .ok_or(AgentError::SessionNotFound)
    }
}
