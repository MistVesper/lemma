use lemma_core::{ApiFormat, Message, ModelRequest, ResolvedTurnPlan, ToolSpec};
use uuid::Uuid;

use crate::agent::tool_runtime::WebToolFilter;

/// One user input and the provider, model, and parameters it was sent with.
#[derive(Debug)]
pub(crate) struct Turn<A> {
    pub(crate) message_id: Uuid,
    pub(crate) content: String,
    pub(crate) provider_id: Uuid,
    pub(crate) model: String,
    pub(crate) adapter: A,
    pub(crate) api_format: ApiFormat,
    /// Context window in tokens of the bound model; `None` when unknown.
    pub(crate) context_window: Option<u32>,
    pub(crate) plan: ResolvedTurnPlan,
}

impl<A> Turn<A> {
    pub(crate) fn web_tools(&self) -> WebToolFilter {
        WebToolFilter {
            search: self.plan.local_web_search,
            fetch: self.plan.local_web_fetch,
        }
    }

    pub(crate) fn model_request(
        &self,
        session_id: Uuid,
        step: u32,
        system_prompt: &str,
        messages: Vec<Message>,
        tools: Vec<ToolSpec>,
    ) -> ModelRequest {
        ModelRequest {
            model: self.model.clone(),
            session_id: Some(session_id.to_string()),
            step,
            system_prompt: Some(system_prompt.to_owned()),
            messages,
            tools,
            capabilities: self.plan.capabilities,
            wire: self.plan.wire.clone(),
        }
    }
}
