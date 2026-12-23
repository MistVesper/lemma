use std::sync::Arc;

use lemma_core::wire::{Reply, Request};
use lemma_core::{Connector, Failure};
use lemma_store::provider::ProviderService;

use crate::agent::Agent;

/// Answers wire requests with the engine's services, whichever host they arrive through.
pub(crate) struct RequestHandler<C: Connector> {
    pub(super) providers: Arc<ProviderService<C>>,
    pub(super) agent: Arc<Agent<C>>,
}

impl<C: Connector> RequestHandler<C> {
    pub(crate) fn new(providers: Arc<ProviderService<C>>, agent: Arc<Agent<C>>) -> Self {
        Self { providers, agent }
    }

    /// The reply of the variant `request` has.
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
                .update_provider(request)
                .await
                .map(Reply::UpdateProvider),
            Request::ResetProvider(request) => self
                .reset_provider(&request.id)
                .await
                .map(Reply::ResetProvider),
            Request::DeleteProvider(request) => self
                .delete_provider(&request.id)
                .await
                .map(|()| Reply::DeleteProvider),
            Request::FetchModels(request) => {
                self.fetch_models(&request.id).await.map(Reply::FetchModels)
            }
            Request::NewModels(request) => Ok(Reply::NewModels(self.new_models(&request).await)),
            Request::CheckProvider(request) => self
                .check_provider(&request)
                .await
                .map(|()| Reply::CheckProvider),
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
            Request::ListSessions => Ok(Reply::ListSessions(self.list_sessions())),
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
            Request::SetSessionLeaf(request) => self
                .set_session_leaf(&request)
                .await
                .map(Reply::SetSessionLeaf),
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
            Request::SendInput(request) => self.send_input(request).await.map(Reply::SendInput),
            Request::AbortSession(request) => self
                .abort_session(&request.session_id)
                .await
                .map(|()| Reply::AbortSession),
        }
    }
}
