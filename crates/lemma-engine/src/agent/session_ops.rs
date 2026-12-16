use std::fmt::Debug;
use std::path::Path;
use std::time::Duration;

use futures::{Stream, StreamExt, stream};
use lemma_core::Connector;
use lemma_exec::adapter::HttpTransport;
use lemma_store::session::{Message as StoredMessage, Session, SessionError};
use uuid::Uuid;

use crate::agent::agent_error::AgentError;
use crate::agent::service::Agent;
use crate::agent::session_event::{SessionEvent, SessionStatusSnapshot, WatchFrame};
use crate::agent::session_tree::SessionTree;

impl<C: Connector, T: HttpTransport + Debug> Agent<C, T> {
    /// Lists all sessions in most-recently-updated order.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when the database fails.
    pub async fn list_sessions(&self) -> Result<Vec<Session>, SessionError> {
        self.sessions.list_sessions().await
    }

    /// Creates a new session.
    ///
    /// # Errors
    ///
    /// [`SessionError::DirectoryNotFound`] or [`SessionError::Store`] on failure.
    pub async fn create_session(&self, directory: Option<&Path>) -> Result<Session, SessionError> {
        self.sessions.create(directory).await
    }

    /// Reads the unsent composer text of `session_id`, or of the session not
    /// created yet when `None`.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when the database fails.
    pub async fn draft(&self, session_id: Option<Uuid>) -> Result<String, SessionError> {
        self.sessions.draft(session_id).await
    }

    /// Stores `text` as the draft of `session_id`, or of the session not
    /// created yet when `None`, deleting it when `text` is empty.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when storing text for an absent session, or
    /// [`SessionError::Store`] when the database fails.
    pub async fn set_draft(
        &self,
        session_id: Option<Uuid>,
        text: &str,
    ) -> Result<(), SessionError> {
        self.sessions.set_draft(session_id, text).await
    }

    /// Loads or serves from memory the complete message tree of `session_id`.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] or [`SessionError::Store`] on failure.
    pub async fn list_messages(&self, session_id: Uuid) -> Result<SessionTree, SessionError> {
        let handle = self.runs.handle(session_id);
        let tree = handle.list_messages(&self.sessions).await?;
        self.runs.evict_over_budget();
        Ok(tree)
    }

    /// Renames `session_id` through its coordinated handle.
    ///
    /// # Errors
    ///
    /// [`SessionError`] when validation, lookup, or storage fails.
    pub async fn rename_session(&self, id: Uuid, title: &str) -> Result<Session, SessionError> {
        let handle = self.runs.handle(id);
        handle.rename(&self.sessions, title).await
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
        let handle = self.runs.handle(session_id);
        match handle.set_leaf(&self.sessions, leaf_id).await? {
            Some(updated) => Ok(updated),
            None => Err(AgentError::SessionBusy),
        }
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
        let handle = self.runs.handle(session_id);
        handle
            .set_message_label(&self.sessions, message_id, label)
            .await
    }

    /// Aborts any active run, waits for it to settle outside the tree lock, marks the
    /// handle deleted, drops open log handles, deletes `<id>.jsonl` then `session_index`,
    /// and removes the session from the registry.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when missing or [`SessionError::Store`] on I/O failure.
    pub async fn delete_session(&self, session_id: Uuid) -> Result<(), SessionError> {
        let handle = self.runs.handle(session_id);
        handle.slot.abort();
        handle.slot.wait_idle().await;
        let mut state = handle.tree_lock.lock().await;
        state.deleted = true;
        state.tree = None;
        state.log = None;
        let res = self.sessions.delete(session_id).await;
        self.runs.remove(session_id);
        drop(state);
        res
    }

    /// Streams reader-coalesced [`WatchFrame`] batches for `session_id`.
    ///
    /// Each tool call keeps the first and last 32 KiB of its streamed output; the middle collapses
    /// into one `[N bytes omitted]` update after every live watcher has read it.
    ///
    /// # Errors
    ///
    /// [`AgentError::SessionNotFound`] when `session_id` does not exist, or [`AgentError::Store`] on database failure.
    pub async fn watch_session_frames(
        &self,
        session_id: Uuid,
        after_seq: u64,
        epoch: u64,
    ) -> Result<impl Stream<Item = WatchFrame> + Send + 'static + use<C, T>, AgentError> {
        self.ensure_session_exists(session_id).await?;
        Ok(self
            .runs
            .watch_frames(session_id, after_seq, epoch, self.runs.coalesce_window))
    }

    /// Replays uncoalesced [`SessionEvent`] items with `seq > after_seq`.
    ///
    /// # Errors
    ///
    /// [`AgentError::SessionNotFound`] when `session_id` does not exist, or [`AgentError::Store`] on database failure.
    pub async fn watch_session(
        &self,
        session_id: Uuid,
        after_seq: u64,
    ) -> Result<impl Stream<Item = SessionEvent> + Send + 'static + use<C, T>, AgentError> {
        self.ensure_session_exists(session_id).await?;
        let frames = self
            .runs
            .watch_frames(session_id, after_seq, 0, Duration::ZERO);
        Ok(frames.flat_map(|frame| stream::iter(frame.events)))
    }

    /// Subscribes to global session running/outcome changes across all sessions.
    pub fn watch_session_statuses(
        &self,
    ) -> impl Stream<Item = Vec<SessionStatusSnapshot>> + Send + 'static + use<C, T> {
        self.runs.watch_statuses()
    }

    /// Clears pending queues and cancels any active run on `session_id`.
    pub fn abort_session(&self, session_id: Uuid) {
        self.runs.abort(session_id);
    }

    /// User message ID of the turn currently running on `session_id`, if any.
    #[must_use]
    pub fn active_message_id(&self, session_id: Uuid) -> Option<Uuid> {
        self.runs.active_message_id(session_id)
    }

    /// Removes retained run state for `session_id`.
    pub fn remove_session(&self, session_id: Uuid) {
        self.runs.remove(session_id);
    }

    /// Number of session trees currently cached in memory.
    #[must_use]
    pub fn resident_tree_count(&self) -> usize {
        self.runs.resident_tree_count()
    }

    /// Triggers global engine shutdown, closing all active watch streams and aborting runs.
    pub fn shutdown(&self) {
        self.runs.shutdown();
    }

    pub(crate) async fn wait_all_idle(&self) {
        self.runs.wait_all_idle().await;
    }

    pub(super) async fn ensure_session_exists(&self, session_id: Uuid) -> Result<(), AgentError> {
        if let Some(handle) = self.runs.existing_handle(session_id) {
            let state = handle.tree_lock.lock().await;
            if !state.deleted && state.tree.is_some() {
                return Ok(());
            }
        }
        self.sessions
            .find(session_id)
            .await?
            .ok_or(AgentError::SessionNotFound)?;
        Ok(())
    }
}
