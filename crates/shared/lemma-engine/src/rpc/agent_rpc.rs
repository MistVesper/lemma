use std::sync::Arc;

use buffa::MessageField;
use buffa_types::google::protobuf::Timestamp;
use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult, ServiceStream};
use futures::StreamExt;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::agent_event::Kind;
use lemma_proto::lemma::v1::{
    AbortMessageRequest, AbortMessageResponse, AgentDelta, AgentEvent, AgentStarted, AgentTurnStarted, ErrorReason,
    ResumeStreamRequest, ResumeStreamResponse, SendMessageRequest, SendMessageResponse, TextDelta, ThinkingDelta,
    ToolCallFinished, ToolCallStarted, agent_delta,
};

use crate::agent::{Agent, AgentError, TurnEvent, TurnRequest};
use crate::model::Connector;
use crate::rpc::parse_id::parse_id;
use crate::session::BranchTarget;

#[derive(Debug)]
pub(crate) struct AgentRpc<C> {
    pub(crate) agent: Arc<Agent<C>>,
}

#[allow(refining_impl_trait)]
impl<C: Connector> v1::AgentService for AgentRpc<C> {
    async fn send_message(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, SendMessageRequest>,
    ) -> ServiceResult<ServiceStream<SendMessageResponse>> {
        let branch = match request.parent_id {
            None => BranchTarget::ActiveLeaf,
            Some("") => BranchTarget::Root,
            Some(id) => BranchTarget::Message(parse_id(id)?),
        };
        let turn = TurnRequest {
            session_id: parse_id(request.session_id)?,
            provider_id: parse_id(request.provider_id)?,
            model: request.model.to_string(),
            content: request.content.to_string(),
            branch,
        };
        let events = self.agent.start(turn).await.map_err(start_error)?;
        let response =
            |event| Ok(SendMessageResponse { event: MessageField::some(agent_event(event)), ..Default::default() });
        Response::stream_ok(Box::pin(events.map(response)))
    }

    async fn abort_message(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, AbortMessageRequest>,
    ) -> ServiceResult<AbortMessageResponse> {
        self.agent.abort(parse_id(request.message_id)?);
        Ok(Response::new(AbortMessageResponse::default()))
    }

    async fn resume_stream(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, ResumeStreamRequest>,
    ) -> ServiceResult<ServiceStream<ResumeStreamResponse>> {
        let offset =
            usize::try_from(request.offset).map_err(|_| ConnectError::invalid_argument("offset is negative"))?;
        let events = self
            .agent
            .resume(parse_id(request.message_id)?, offset)
            .ok_or_else(|| lemma_proto::app_error(ErrorReason::TurnNotRunning))?;
        let response =
            |event| Ok(ResumeStreamResponse { event: MessageField::some(agent_event(event)), ..Default::default() });
        Response::stream_ok(Box::pin(events.map(response)))
    }
}

fn start_error(e: AgentError) -> ConnectError {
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

fn agent_event(event: TurnEvent) -> AgentEvent {
    let (at, kind) = match event {
        TurnEvent::UserAppended { id, parent_id, at } => {
            let parent_id = parent_id.map(|id| id.to_string());
            (at, Kind::Started(Box::new(AgentStarted { message_id: id.to_string(), parent_id, ..Default::default() })))
        }
        TurnEvent::AssistantStarted { id, parent_id, at } => {
            let started =
                AgentTurnStarted { message_id: id.to_string(), parent_id: parent_id.to_string(), ..Default::default() };
            (at, Kind::TurnStarted(Box::new(started)))
        }
        TurnEvent::Delta { delta, at } => {
            let part = agent_delta::Part::Text(Box::new(TextDelta { content: delta, ..Default::default() }));
            (at, Kind::Delta(Box::new(AgentDelta { part: Some(part), ..Default::default() })))
        }
        TurnEvent::ThinkingDelta { delta, at } => {
            let part = agent_delta::Part::Thinking(Box::new(ThinkingDelta { content: delta, ..Default::default() }));
            (at, Kind::Delta(Box::new(AgentDelta { part: Some(part), ..Default::default() })))
        }
        TurnEvent::ToolStarted { id, name, arguments, at } => {
            let started = ToolCallStarted { call_id: id, name, arguments, ..Default::default() };
            (at, Kind::ToolCallStarted(Box::new(started)))
        }
        TurnEvent::ToolFinished { id, content, is_error, at } => {
            let finished = ToolCallFinished { call_id: id, content, is_error, ..Default::default() };
            (at, Kind::ToolCallFinished(Box::new(finished)))
        }
        TurnEvent::TurnAborted { at } => (at, Kind::Aborted(Box::default())),
        TurnEvent::TurnFailed { message, at } => {
            (at, Kind::Error(Box::new(v1::AgentError { message, ..Default::default() })))
        }
        TurnEvent::AssistantDone { at } => (at, Kind::Done(Box::default())),
    };
    AgentEvent { kind: Some(kind), occurred_at: Timestamp::from(at).into(), ..Default::default() }
}
