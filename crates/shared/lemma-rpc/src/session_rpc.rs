use std::path::Path;
use std::sync::Arc;

use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};

use lemma_agent::Agent;
use lemma_model::Connector;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::{
    CreateSessionRequest, CreateSessionResponse, DeleteSessionRequest, DeleteSessionResponse,
    ErrorReason, ListMessagesRequest, ListMessagesResponse, ListSessionsRequest,
    ListSessionsResponse, RenameSessionRequest, RenameSessionResponse, SetMessageLabelRequest,
    SetMessageLabelResponse, SetSessionLeafRequest, SetSessionLeafResponse,
};
use lemma_session::{SessionError, SessionService};

use crate::parse_id::parse_id;
use crate::session_mapping::{message_to_proto, session_to_proto};

pub(crate) struct SessionRpc<C: Connector> {
    domain: SessionService,
    agent: Arc<Agent<C>>,
}

impl<C: Connector> SessionRpc<C> {
    #[must_use]
    pub(crate) fn new(domain: SessionService, agent: Arc<Agent<C>>) -> Self {
        Self { domain, agent }
    }
}

fn map_domain(e: SessionError) -> ConnectError {
    match e {
        SessionError::TitleRequired => lemma_proto::app_error(ErrorReason::TitleRequired),
        SessionError::NotFound => lemma_proto::app_error(ErrorReason::SessionNotFound),
        SessionError::MessageNotFound => lemma_proto::app_error(ErrorReason::MessageNotFound),
        SessionError::InvalidBranchPoint => lemma_proto::app_error(ErrorReason::InvalidBranchPoint),
        SessionError::DirectoryNotFound(_) => {
            lemma_proto::app_error(ErrorReason::DirectoryNotFound)
        }
        e @ (SessionError::InvalidBlobHash(_)
        | SessionError::Missing(_)
        | SessionError::Store(_)) => ConnectError::internal(e.to_string()),
    }
}

#[allow(refining_impl_trait)]
impl<C: Connector> v1::SessionService for SessionRpc<C> {
    async fn list_sessions(
        &self,
        _ctx: RequestContext,
        _request: ServiceRequest<'_, ListSessionsRequest>,
    ) -> ServiceResult<ListSessionsResponse> {
        let list = self.domain.list_sessions().await.map_err(map_domain)?;
        Response::ok(ListSessionsResponse {
            sessions: list
                .iter()
                .map(|c| session_to_proto(c, self.agent.active_message_id(c.id)))
                .collect(),
            ..Default::default()
        })
    }

    async fn create_session(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, CreateSessionRequest>,
    ) -> ServiceResult<CreateSessionResponse> {
        let directory = request.directory.map(Path::new);
        let c = self.domain.create(directory).await.map_err(map_domain)?;
        Response::ok(CreateSessionResponse {
            session: session_to_proto(&c, self.agent.active_message_id(c.id)).into(),
            ..Default::default()
        })
    }

    async fn rename_session(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, RenameSessionRequest>,
    ) -> ServiceResult<RenameSessionResponse> {
        let id = parse_id(request.id)?;
        let c = self
            .domain
            .rename(id, request.title)
            .await
            .map_err(map_domain)?;
        Response::ok(RenameSessionResponse {
            session: session_to_proto(&c, self.agent.active_message_id(c.id)).into(),
            ..Default::default()
        })
    }

    async fn list_messages(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, ListMessagesRequest>,
    ) -> ServiceResult<ListMessagesResponse> {
        let session_id = parse_id(request.session_id)?;
        let tree = self
            .domain
            .list_messages(session_id)
            .await
            .map_err(map_domain)?;
        Response::ok(ListMessagesResponse {
            messages: tree.messages.iter().map(message_to_proto).collect(),
            leaf_id: tree.leaf_id.map(|id| id.to_string()),
            active_message_id: self
                .agent
                .active_message_id(session_id)
                .map(|id| id.to_string()),
            ..Default::default()
        })
    }

    async fn set_session_leaf(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, SetSessionLeafRequest>,
    ) -> ServiceResult<SetSessionLeafResponse> {
        let session_id = parse_id(request.session_id)?;
        if self.agent.active_message_id(session_id).is_some() {
            return Err(lemma_proto::app_error(ErrorReason::SessionBusy));
        }
        let leaf_id = match request.leaf_id {
            None | Some("") => None,
            Some(id) => Some(parse_id(id)?),
        };
        let c = self
            .domain
            .set_leaf(session_id, leaf_id)
            .await
            .map_err(map_domain)?;
        Response::ok(SetSessionLeafResponse {
            session: session_to_proto(&c, None).into(),
            ..Default::default()
        })
    }

    async fn set_message_label(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, SetMessageLabelRequest>,
    ) -> ServiceResult<SetMessageLabelResponse> {
        let session_id = parse_id(request.session_id)?;
        let message_id = parse_id(request.message_id)?;
        let message = self
            .domain
            .set_message_label(session_id, message_id, request.label)
            .await
            .map_err(map_domain)?;
        Response::ok(SetMessageLabelResponse {
            message: message_to_proto(&message).into(),
            ..Default::default()
        })
    }

    async fn delete_session(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, DeleteSessionRequest>,
    ) -> ServiceResult<DeleteSessionResponse> {
        let id = parse_id(request.id)?;
        self.domain.delete(id).await.map_err(map_domain)?;
        self.agent.remove_session(id);
        Response::ok(DeleteSessionResponse::default())
    }
}
