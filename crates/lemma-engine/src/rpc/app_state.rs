use std::sync::Arc;

use lemma_core::Connector;
use lemma_store::provider::ProviderService;

use crate::agent::Agent;
use crate::rpc::agent_rpc::AgentRpc;
use crate::rpc::provider_rpc::ProviderRpc;
use crate::rpc::session_rpc::SessionRpc;

pub(crate) struct AppState<C: Connector> {
    pub(crate) providers: ProviderRpc<C>,
    pub(crate) sessions: SessionRpc<C>,
    pub(crate) agent: AgentRpc<C>,
}

impl<C: Connector> AppState<C> {
    pub(crate) fn new(providers: Arc<ProviderService<C>>, agent: &Arc<Agent<C>>) -> Self {
        Self {
            providers: ProviderRpc::new(providers),
            sessions: SessionRpc::new(Arc::clone(agent)),
            agent: AgentRpc::new(Arc::clone(agent)),
        }
    }
}
