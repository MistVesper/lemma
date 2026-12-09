use std::sync::Arc;

use buffa::MessageField;
use connectrpc::{
    ConnectError, RequestContext, Response, ServiceRequest, ServiceResult, ServiceStream,
};
use lemma_agent::{
    Agent, AgentError, BranchTarget, InputDelivery, InputDisposition, SendInputRequest,
};
use lemma_model::Connector;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::{
    AbortSessionRequest, AbortSessionResponse, ErrorReason, SendInputResponse, WatchSessionRequest,
    WatchSessionResponse,
};

use crate::agent_event::session_event;
use crate::openai_chat_enums::web_search_mode_from_proto;
use crate::parse_id::parse_id;
use crate::request_options_mapping::request_options_from_proto;

pub(crate) struct AgentRpc<C: Connector> {
    agent: Arc<Agent<C>>,
}

impl<C: Connector> AgentRpc<C> {
    #[must_use]
    pub(crate) fn new(agent: Arc<Agent<C>>) -> Self {
        Self { agent }
    }
}

fn map_agent_error(e: AgentError) -> ConnectError {
    match e {
        AgentError::ContentRequired => lemma_proto::app_error(ErrorReason::ContentRequired),
        AgentError::ModelRequired => lemma_proto::app_error(ErrorReason::ModelRequired),
        AgentError::ProviderNotFound => lemma_proto::app_error(ErrorReason::ProviderNotFound),
        AgentError::SessionNotFound => lemma_proto::app_error(ErrorReason::SessionNotFound),
        AgentError::MessageNotFound => lemma_proto::app_error(ErrorReason::MessageNotFound),
        AgentError::InvalidBranchPoint => lemma_proto::app_error(ErrorReason::InvalidBranchPoint),
        AgentError::SessionBusy => lemma_proto::app_error(ErrorReason::SessionBusy),
        AgentError::DirectoryNotFound(_) => lemma_proto::app_error(ErrorReason::DirectoryNotFound),
        other @ (AgentError::Provider(_) | AgentError::Store(_) | AgentError::Workspace(_)) => {
            ConnectError::internal(other.to_string())
        }
    }
}

#[allow(refining_impl_trait)]
impl<C: Connector> v1::AgentService for AgentRpc<C> {
    async fn send_input(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, v1::SendInputRequest>,
    ) -> ServiceResult<SendInputResponse> {
        let branch = match request.parent_id {
            None => BranchTarget::ActiveLeaf,
            Some("") => BranchTarget::Root,
            Some(id) => BranchTarget::Message(parse_id(id)?),
        };
        let delivery = match request.delivery.as_known() {
            Some(v1::InputDelivery::Steer) => InputDelivery::Steer,
            Some(v1::InputDelivery::FollowUp) => InputDelivery::FollowUp,
            None | Some(v1::InputDelivery::Unspecified | v1::InputDelivery::Start) => {
                InputDelivery::Start
            }
        };
        let result = self
            .agent
            .send_input(SendInputRequest {
                session_id: parse_id(request.session_id)?,
                provider_id: parse_id(request.provider_id)?,
                model: request.model.to_string(),
                content: request.content.to_string(),
                delivery,
                branch,
                web_search_mode: web_search_mode_from_proto(request.web_search_mode.as_known()),
                options: request_options_from_proto(request.options.as_option()),
            })
            .await
            .map_err(map_agent_error)?;
        let disposition = match result.disposition {
            InputDisposition::Started => v1::InputDisposition::Started,
            InputDisposition::QueuedSteer => v1::InputDisposition::QueuedSteer,
            InputDisposition::QueuedFollowUp => v1::InputDisposition::QueuedFollowUp,
        };
        Response::ok(SendInputResponse {
            message_id: result.message_id.to_string(),
            disposition: disposition.into(),
            ..Default::default()
        })
    }

    async fn watch_session(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, WatchSessionRequest>,
    ) -> ServiceResult<ServiceStream<WatchSessionResponse>> {
        use futures::StreamExt;

        let events = self
            .agent
            .watch_session(parse_id(request.session_id)?, request.after_seq)
            .await
            .map_err(map_agent_error)?;
        Response::stream_ok(Box::pin(events.map(|event| {
            Ok(WatchSessionResponse {
                event: MessageField::some(session_event(event)),
                ..Default::default()
            })
        })))
    }

    async fn abort_session(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, AbortSessionRequest>,
    ) -> ServiceResult<AbortSessionResponse> {
        self.agent.abort_session(parse_id(request.session_id)?);
        Response::ok(AbortSessionResponse::default())
    }
}
