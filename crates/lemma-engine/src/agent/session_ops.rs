use std::path::Path;
use std::sync::Arc;

use futures::Stream;
use lemma_core::wire::SessionSettings;
use lemma_session::{Message as StoredMessage, Session, SessionError, SessionTree};
use lemma_workspace::{CancelToken, HostDirectoryError, HostDirectoryList, WorkspaceError};
use uuid::Uuid;

use crate::agent::agent_error::AgentError;
use crate::agent::detached::detached;
use crate::agent::service::Agent;
use crate::agent::session_event::WatchFrame;
use crate::agent::session_table::{ConnectionId, SessionListChange, SessionRow, SessionTable};
use crate::agent::session_watch;

impl Agent {
    /// The canonical forms of `directories`, which sessions can be bound to.
    ///
    /// # Errors
    ///
    /// The error of [`WorkspaceService::normalize_directories`](lemma_workspace::WorkspaceService::normalize_directories).
    pub async fn normalize_directories(
        &self,
        directories: &[String],
    ) -> Result<Vec<String>, WorkspaceError> {
        self.workspaces.normalize_directories(directories).await
    }

    /// Creates a new session bound to `directories`, which are
    /// [normalized](Self::normalize_directories), and controlled by `creator`; without any, it
    /// works in a scratch directory of its own.
    ///
    /// # Errors
    ///
    /// The error of [`SessionService::create`](lemma_session::SessionService::create).
    pub async fn create_session(
        &self,
        directories: Vec<String>,
        settings: Option<SessionSettings>,
        creator: ConnectionId,
    ) -> Result<Session, SessionError> {
        let sessions = self.sessions.clone();
        let table = Arc::clone(&self.open_sessions.table);
        detached(async move {
            let session = sessions.create(directories, settings).await?;
            table.insert(&session, creator);
            Ok(session)
        })
        .await
    }

    /// Lists the directories in `path`, or in the start place when `path` is `None`, without
    /// the data directory.
    ///
    /// # Errors
    ///
    /// The error of [`lemma_workspace::list_host_directories`].
    pub(crate) async fn list_directories(
        &self,
        path: Option<&Path>,
    ) -> Result<HostDirectoryList, HostDirectoryError> {
        lemma_workspace::list_host_directories(path, Some(self.workspaces.data_dir())).await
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
        match session_id.map(|id| self.open_sessions.open(id)) {
            Some(Ok(handle)) => handle.set_draft(text).await,
            None | Some(Err(_)) => self.sessions.set_draft(session_id, text).await,
        }
    }

    /// Reads the stored request settings of `session_id`, or of the session not created yet
    /// when `None`.
    pub async fn session_settings(&self, session_id: Option<Uuid>) -> SessionSettings {
        self.sessions.session_settings(session_id).await
    }

    /// Stores `settings` for `session_id`, or for the session not created yet when `None`.
    /// A session's settings are stored under its session lock, so a session being deleted
    /// cannot gain new ones.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when storing non-empty settings for an absent session, or
    /// [`SessionError::Store`] when writing `session_settings.json` fails.
    pub async fn set_session_settings(
        &self,
        session_id: Option<Uuid>,
        settings: SessionSettings,
    ) -> Result<(), SessionError> {
        match session_id.map(|id| self.open_sessions.open(id)) {
            Some(Ok(handle)) => handle.set_session_settings(settings).await,
            None | Some(Err(_)) => {
                self.sessions
                    .set_session_settings(session_id, settings)
                    .await
            }
        }
    }

    /// Reads the complete message tree of `session_id`, from its log unless the session is
    /// in memory.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] or [`SessionError::Store`] on failure.
    pub async fn list_messages(&self, session_id: Uuid) -> Result<SessionTree, SessionError> {
        self.read_session(session_id).await.map(|(tree, _)| tree)
    }

    /// Reads the message tree of `session_id` with its listed row at the same instant.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] or [`SessionError::Store`] on failure.
    pub(crate) async fn read_session(
        &self,
        session_id: Uuid,
    ) -> Result<(SessionTree, SessionRow), SessionError> {
        let handle = self.open_sessions.open(session_id)?;
        detached(async move { handle.read().await }).await
    }

    /// Renames `session_id` through its coordinated handle.
    ///
    /// # Errors
    ///
    /// [`SessionError`] when validation, lookup, or storage fails.
    pub async fn rename_session(&self, id: Uuid, title: &str) -> Result<Session, SessionError> {
        let handle = self.open_sessions.open(id)?;
        let title = title.to_owned();
        detached(async move { handle.rename(&title).await }).await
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
        let handle = self.open_sessions.open(session_id)?;
        detached(async move { handle.set_leaf(leaf_id).await }).await
    }

    /// Replaces the directories `session_id` is bound to while idle; an empty list returns it to
    /// its scratch directory.
    ///
    /// # Errors
    ///
    /// [`AgentError::SessionBusy`] when running, or [`AgentError`] mapped from [`SessionError`].
    pub async fn set_session_directories(
        &self,
        session_id: Uuid,
        directories: &[String],
    ) -> Result<Session, AgentError> {
        let handle = self.open_sessions.open(session_id)?;
        let directories = self.normalize_directories(directories).await?;
        detached(async move { handle.set_directories(directories).await }).await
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
    ) -> Result<Arc<StoredMessage>, SessionError> {
        let handle = self.open_sessions.open(session_id)?;
        let label = label.to_owned();
        detached(async move { handle.set_message_label(message_id, &label).await }).await
    }

    /// Aborts any active run, waits for it to end, then deletes the session's draft,
    /// scratch directory, and log, and keeps the directories it was bound to.
    ///
    /// A failed deletion leaves the session listed and usable, and calling this again
    /// finishes the job.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when missing or [`SessionError::Store`] on I/O failure.
    pub async fn delete_session(&self, session_id: Uuid) -> Result<(), SessionError> {
        let open_sessions = Arc::clone(&self.open_sessions);
        let handle = open_sessions.open(session_id)?;
        let workspaces = self.workspaces.clone();
        detached(async move { handle.delete(&open_sessions, &workspaces).await }).await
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
    ) -> Result<impl Stream<Item = WatchFrame> + Send + 'static + use<>, AgentError> {
        Ok(session_watch::watch_frames(
            Arc::clone(&self.open_sessions),
            self.open_sessions.open(session_id)?,
            after_seq,
            epoch,
        ))
    }

    /// Streams the complete session list, then every change of it, merged per session while
    /// the watcher is busy.
    pub fn watch_sessions(&self) -> impl Stream<Item = SessionListChange> + Send + 'static + use<> {
        self.table().subscribe(self.shutdown_token().clone())
    }

    /// Clears pending queues and cancels any active run on `session_id`.
    pub async fn abort_session(&self, session_id: Uuid) {
        if let Some(handle) = self.open_sessions.find(session_id) {
            let abort = async move { Ok::<_, SessionError>(handle.abort().await) };
            let _ = detached(abort).await;
        }
    }

    /// User message ID of the turn currently running on `session_id`, if any.
    #[must_use]
    pub fn active_message_id(&self, session_id: Uuid) -> Option<Uuid> {
        self.table().active_message_id(session_id)
    }

    /// Triggers global engine shutdown, closing all active watch streams and aborting runs.
    pub fn shutdown(&self) {
        self.open_sessions.shutdown.cancel_immediate();
    }

    /// The listed sessions and the connections that control them.
    pub(crate) fn table(&self) -> &SessionTable {
        &self.open_sessions.table
    }

    /// Cancelled once [`Self::shutdown`] has been called.
    pub(crate) fn shutdown_token(&self) -> &CancelToken {
        &self.open_sessions.shutdown
    }

    pub(crate) async fn wait_all_idle(&self) {
        self.open_sessions.wait_all_idle().await;
    }
}
