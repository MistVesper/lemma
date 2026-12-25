use lemma_core::Connector;
use lemma_core::wire::Workspace;
use lemma_store::session::SessionError;

use crate::agent::service::Agent;

impl<C: Connector> Agent<C> {
    /// Lists the workspaces sessions can be bound to.
    ///
    /// # Errors
    ///
    /// The error of [`SessionService::list_workspaces`](lemma_store::session::SessionService::list_workspaces).
    pub(crate) async fn list_workspaces(&self) -> Result<Vec<Workspace>, SessionError> {
        self.sessions.list_workspaces().await
    }

    /// Creates the workspace `name`.
    ///
    /// # Errors
    ///
    /// The error of [`SessionService::create_workspace`](lemma_store::session::SessionService::create_workspace).
    pub(crate) async fn create_workspace(&self, name: &str) -> Result<Workspace, SessionError> {
        self.sessions.create_workspace(name).await
    }

    /// Deletes the workspace `name`, which no session may be bound to.
    ///
    /// # Errors
    ///
    /// The error of [`SessionService::delete_workspace`](lemma_store::session::SessionService::delete_workspace).
    pub(crate) async fn delete_workspace(&self, name: &str) -> Result<(), SessionError> {
        self.sessions.delete_workspace(name).await
    }
}
