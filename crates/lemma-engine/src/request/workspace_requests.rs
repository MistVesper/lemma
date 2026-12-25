use lemma_core::Failure;
use lemma_core::wire::{CreateWorkspaceRequest, DeleteWorkspaceRequest, Workspace};

use crate::request::request_failure::from_workspace;

use super::RequestHandler;

impl RequestHandler {
    pub(super) async fn list_workspaces(&self) -> Result<Vec<Workspace>, Failure> {
        self.agent.list_workspaces().await.map_err(from_workspace)
    }

    pub(super) async fn create_workspace(
        &self,
        request: &CreateWorkspaceRequest,
    ) -> Result<Workspace, Failure> {
        let created = self.agent.create_workspace(&request.name).await;
        created.map_err(from_workspace)
    }

    pub(super) async fn delete_workspace(
        &self,
        request: &DeleteWorkspaceRequest,
    ) -> Result<(), Failure> {
        let deleted = self.agent.delete_workspace(&request.name).await;
        deleted.map_err(from_workspace)
    }
}
