use std::sync::Arc;

use lemma_core::wire::{Reply, Request, SetDraftRequest, SetSessionSettingsRequest};
use lemma_core::{Failure, FailureReason};
use lemma_provider::ProviderService;
use lemma_workspace::EnvironmentService;

use crate::agent::{Agent, ConnectionId};
use crate::request::request_failure::{parse_id, rejected};

/// Answers the wire requests of one connection with the engine's services, whichever host they
/// arrive through.
pub(crate) struct RequestHandler {
    pub(super) providers: Arc<ProviderService>,
    pub(super) environment: Arc<EnvironmentService>,
    pub(super) agent: Arc<Agent>,
    pub(super) caller: ConnectionId,
}

impl RequestHandler {
    pub(crate) fn new(
        providers: Arc<ProviderService>,
        environment: Arc<EnvironmentService>,
        agent: Arc<Agent>,
        caller: ConnectionId,
    ) -> Self {
        Self {
            providers,
            environment,
            agent,
            caller,
        }
    }

    /// The handler of `caller` over the same services.
    pub(crate) fn of(&self, caller: ConnectionId) -> Self {
        Self::new(
            Arc::clone(&self.providers),
            Arc::clone(&self.environment),
            Arc::clone(&self.agent),
            caller,
        )
    }

    /// Settles who controls the session `request` names, before [`Self::call`] carries the
    /// request out. Calling this in the order a connection sends its requests makes them count
    /// in that order, however long each one runs.
    ///
    /// # Errors
    ///
    /// [`FailureReason::SessionControlledElsewhere`] for a change of a session another
    /// connection controls, or [`FailureReason::Internal`] for a malformed session id.
    pub(crate) fn admit(&self, request: &Request) -> Result<(), Failure> {
        let (table, caller) = (self.agent.table(), self.caller);
        let changed_id = match request {
            Request::ListMessages(request) => {
                table.claim(parse_id(&request.session_id)?, caller);
                return Ok(());
            }
            Request::TakeControl(request) => {
                table.take(parse_id(&request.session_id)?, caller);
                return Ok(());
            }
            Request::ReleaseControl(request) => {
                table.release(parse_id(&request.session_id)?, caller);
                return Ok(());
            }
            Request::SendInput(request) => &request.session_id,
            Request::SetSessionLeaf(request) => &request.session_id,
            Request::SetSessionDirectories(request) => &request.session_id,
            Request::SetMessageLabel(request) => &request.session_id,
            Request::RenameSession(request) => &request.id,
            Request::DeleteSession(request) => &request.id,
            Request::SetDraft(SetDraftRequest {
                session_id: Some(session_id),
                ..
            })
            | Request::SetSessionSettings(SetSessionSettingsRequest {
                session_id: Some(session_id),
                ..
            }) => session_id,
            Request::SetDraft(SetDraftRequest {
                session_id: None, ..
            })
            | Request::SetSessionSettings(SetSessionSettingsRequest {
                session_id: None, ..
            })
            | Request::GetDraft(_)
            | Request::GetSessionSettings(_)
            | Request::CreateSession(_)
            | Request::ListDirectories(_)
            | Request::ListWorkspaces
            | Request::CreateWorkspace(_)
            | Request::DeleteWorkspace(_)
            | Request::GetEnvironment
            | Request::UpdateEnvironment(_)
            | Request::AbortSession(_)
            | Request::ListProviders
            | Request::CreateProvider(_)
            | Request::UpdateProvider(_)
            | Request::UpdateProviderEndpoint(_)
            | Request::AddProviderEndpoint(_)
            | Request::RemoveProviderEndpoint(_)
            | Request::ResetProvider(_)
            | Request::DeleteProvider(_)
            | Request::FetchModels(_)
            | Request::NewModels(_)
            | Request::CheckProvider(_)
            | Request::SetDefaultModel(_)
            | Request::ListWebProviders
            | Request::UpdateWebProvider(_)
            | Request::SetWebProviderOrder(_) => return Ok(()),
        };
        if table.claim(parse_id(changed_id)?, caller) {
            Ok(())
        } else {
            Err(rejected(FailureReason::SessionControlledElsewhere))
        }
    }

    /// Answers `request`, which [`Self::admit`] has let through, with the [`Reply`] variant of
    /// the same name.
    ///
    /// # Errors
    ///
    /// The [`Failure`] clients show; internal and provider failures are also logged.
    pub(crate) async fn call(&self, request: Request) -> Result<Reply, Failure> {
        match request {
            Request::ListProviders => Ok(Reply::ListProviders(self.list_providers().await)),
            Request::CreateProvider(request) => self
                .create_provider(request)
                .await
                .map(Reply::CreateProvider),
            Request::UpdateProvider(request) => self
                .update_provider(&request)
                .await
                .map(Reply::UpdateProvider),
            Request::UpdateProviderEndpoint(request) => self
                .update_provider_endpoint(request)
                .await
                .map(Reply::UpdateProviderEndpoint),
            Request::AddProviderEndpoint(request) => self
                .add_provider_endpoint(&request)
                .await
                .map(Reply::AddProviderEndpoint),
            Request::RemoveProviderEndpoint(request) => self
                .remove_provider_endpoint(&request.endpoint_id)
                .await
                .map(Reply::RemoveProviderEndpoint),
            Request::ResetProvider(request) => self
                .reset_provider(&request.id)
                .await
                .map(Reply::ResetProvider),
            Request::DeleteProvider(request) => self
                .delete_provider(&request.id)
                .await
                .map(|()| Reply::DeleteProvider),
            Request::FetchModels(request) => self
                .fetch_models(&request.endpoint_id)
                .await
                .map(Reply::FetchModels),
            Request::NewModels(request) => Ok(Reply::NewModels(self.new_models(&request).await)),
            Request::CheckProvider(request) => self
                .check_provider(&request)
                .await
                .map(|()| Reply::CheckProvider),
            Request::SetDefaultModel(request) => self
                .set_default_model(request.model)
                .await
                .map(|()| Reply::SetDefaultModel),
            Request::ListWebProviders => {
                Ok(Reply::ListWebProviders(self.list_web_providers().await))
            }
            Request::UpdateWebProvider(request) => self
                .update_web_provider(request)
                .await
                .map(Reply::UpdateWebProvider),
            Request::SetWebProviderOrder(request) => self
                .set_web_provider_order(&request)
                .await
                .map(Reply::SetWebProviderOrder),
            Request::CreateSession(request) => self
                .create_session(&request)
                .await
                .map(Reply::CreateSession),
            Request::RenameSession(request) => self
                .rename_session(&request)
                .await
                .map(Reply::RenameSession),
            Request::ListMessages(request) => self
                .list_messages(&request.session_id)
                .await
                .map(Reply::ListMessages),
            Request::TakeControl(request) => self
                .listed(parse_id(&request.session_id)?)
                .map(Reply::TakeControl),
            Request::ReleaseControl(_) => Ok(Reply::ReleaseControl),
            Request::SetSessionLeaf(request) => self
                .set_session_leaf(&request)
                .await
                .map(Reply::SetSessionLeaf),
            Request::SetSessionDirectories(request) => self
                .set_session_directories(&request)
                .await
                .map(Reply::SetSessionDirectories),
            Request::ListDirectories(request) => self
                .list_directories(&request)
                .await
                .map(Reply::ListDirectories),
            Request::ListWorkspaces => self.list_workspaces().await.map(Reply::ListWorkspaces),
            Request::CreateWorkspace(request) => self
                .create_workspace(&request)
                .await
                .map(Reply::CreateWorkspace),
            Request::DeleteWorkspace(request) => self
                .delete_workspace(&request)
                .await
                .map(|()| Reply::DeleteWorkspace),
            Request::SetMessageLabel(request) => self
                .set_message_label(&request)
                .await
                .map(Reply::SetMessageLabel),
            Request::DeleteSession(request) => self
                .delete_session(&request.id)
                .await
                .map(|()| Reply::DeleteSession),
            Request::GetDraft(request) => self.get_draft(&request).await.map(Reply::GetDraft),
            Request::SetDraft(request) => self.set_draft(&request).await.map(|()| Reply::SetDraft),
            Request::GetSessionSettings(request) => self
                .get_session_settings(&request)
                .await
                .map(Reply::GetSessionSettings),
            Request::SetSessionSettings(request) => self
                .set_session_settings(request)
                .await
                .map(|()| Reply::SetSessionSettings),
            Request::SendInput(request) => self.send_input(request).await.map(Reply::SendInput),
            Request::AbortSession(request) => self
                .abort_session(&request.session_id)
                .await
                .map(|()| Reply::AbortSession),
            Request::GetEnvironment => Ok(Reply::GetEnvironment(self.get_environment().await)),
            Request::UpdateEnvironment(request) => self
                .update_environment(&request)
                .await
                .map(Reply::UpdateEnvironment),
        }
    }
}
