use lemma_core::wire::SessionSettings;
use lemma_session::SessionError;
use lemma_workspace::WorkspaceService;

use crate::agent::open_sessions::OpenSessions;

use super::SessionHandle;
use super::session_state::SessionState;

impl SessionHandle {
    /// Aborts the active run, waits for it to end, then deletes the session's files.
    /// Unless that fails, the session answers as deleted from the start; it stays listed until
    /// its files are gone.
    pub(crate) async fn delete(
        &self,
        open_sessions: &OpenSessions,
        workspaces: &WorkspaceService,
    ) -> Result<(), SessionError> {
        {
            let mut state = self.state.lock().await;
            state.begin_deletion()?;
            self.abort_run(&mut state);
        }
        self.wait_idle().await;
        let mut state = self.state.lock().await;
        state.unload();
        let deleted = self.delete_files(workspaces).await;
        if deleted.is_ok() {
            *state = SessionState::Deleted;
            open_sessions.release_run(self.session_id);
            self.table.remove(self.session_id);
        } else {
            *state = SessionState::Unloaded;
            let draft = self.sessions.draft(Some(self.session_id)).await;
            self.table.set_draft(self.session_id, &draft);
        }
        deleted
    }

    /// Deletes the draft, then the scratch directory, then the log, which keeps the session
    /// listed until the end.
    async fn delete_files(&self, workspaces: &WorkspaceService) -> Result<(), SessionError> {
        let id = self.session_id;
        self.sessions.set_draft(Some(id), "").await?;
        self.sessions
            .set_session_settings(Some(id), SessionSettings::default())
            .await?;
        workspaces.delete_scratch(id).await?;
        self.sessions.delete(id).await
    }
}
