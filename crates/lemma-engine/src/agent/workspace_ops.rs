use lemma_core::wire::Workspace;
use lemma_workspace::WorkspaceError;

use crate::agent::service::Agent;

impl Agent {
    /// Lists the workspaces sessions can be bound to.
    ///
    /// # Errors
    ///
    /// The error of [`WorkspaceService::list`](lemma_workspace::WorkspaceService::list).
    pub(crate) async fn list_workspaces(&self) -> Result<Vec<Workspace>, WorkspaceError> {
        self.workspaces.list().await
    }

    /// Creates the workspace `name`.
    ///
    /// # Errors
    ///
    /// The error of [`WorkspaceService::create`](lemma_workspace::WorkspaceService::create).
    pub(crate) async fn create_workspace(&self, name: &str) -> Result<Workspace, WorkspaceError> {
        self.workspaces.create(name).await
    }

    /// Deletes the workspace `name`, which no session may be bound to.
    ///
    /// # Errors
    ///
    /// The error of [`WorkspaceService::delete`](lemma_workspace::WorkspaceService::delete).
    pub(crate) async fn delete_workspace(&self, name: &str) -> Result<(), WorkspaceError> {
        self.workspaces
            .delete(name, |directory| self.sessions.is_bound(directory))
            .await
    }
}
