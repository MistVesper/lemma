use std::sync::Arc;

use connectrpc::{
    ConnectError, RequestContext, Response, ServiceRequest, ServiceResult, ServiceStream,
};
use futures::StreamExt;
use lemma_core::Connector;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::send_input_request::BranchView;
use lemma_proto::lemma::v1::{
    AbortSessionRequest, AbortSessionResponse, ErrorReason, SendInputResponse, WatchSessionRequest,
    WatchSessionResponse, WatchSessionStatusesRequest, WatchSessionStatusesResponse,
};

use crate::agent::{
    Agent, AgentError, BranchTarget, InputDelivery, InputDisposition, SendInputRequest,
};
use crate::rpc::agent_event::{
    status_to_proto, turn_params_from_proto, watch_frame_to_proto, web_search_mode_from_proto,
};
use crate::rpc::parse_id::parse_id;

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
        AgentError::TitleRequired => lemma_proto::app_error(ErrorReason::TitleRequired),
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
        let branch = match &request.branch {
            Some(BranchView::FromRoot(true)) => BranchTarget::Root,
            Some(BranchView::FromRoot(false)) | None => BranchTarget::ActiveLeaf,
            Some(BranchView::ParentMessageId(id)) => BranchTarget::Message(parse_id(id)?),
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
                params: turn_params_from_proto(request.params.as_option()),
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
        let frames = self
            .agent
            .watch_session_frames(
                parse_id(request.session_id)?,
                request.after_seq,
                request.epoch,
            )
            .await
            .map_err(map_agent_error)?;
        Response::stream_ok(Box::pin(
            frames.map(|frame| Ok(watch_frame_to_proto(frame))),
        ))
    }

    async fn watch_session_statuses(
        &self,
        _ctx: RequestContext,
        _request: ServiceRequest<'_, WatchSessionStatusesRequest>,
    ) -> ServiceResult<ServiceStream<WatchSessionStatusesResponse>> {
        let stream = self.agent.watch_session_statuses();
        Response::stream_ok(Box::pin(stream.map(|changed| {
            Ok(WatchSessionStatusesResponse {
                changed: changed.into_iter().map(status_to_proto).collect(),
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
