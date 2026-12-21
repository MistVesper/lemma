#![deny(clippy::wildcard_enum_match_arm)]

use std::path::Path;
use std::sync::Arc;

use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use lemma_core::Connector;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::field_violation::{Field, Rule};
use lemma_proto::lemma::v1::{
    CreateSessionRequest, CreateSessionResponse, DeleteSessionRequest, DeleteSessionResponse,
    GetDraftRequest, GetDraftResponse, ListMessagesRequest, ListMessagesResponse,
    ListSessionsRequest, ListSessionsResponse, RenameSessionRequest, RenameSessionResponse,
    SetDraftRequest, SetDraftResponse, SetMessageLabelRequest, SetMessageLabelResponse,
    SetSessionLeafRequest, SetSessionLeafResponse,
};
use lemma_store::session::SessionError;

use crate::agent::Agent;
use crate::rpc::agent_rpc::map_agent_error;
use crate::rpc::connect_error;
use crate::rpc::parse_id::parse_id;
use crate::rpc::service_stub;
use crate::rpc::session_mapping::{message_to_proto, session_to_proto};

pub(crate) struct SessionRpc<C: Connector> {
    agent: Arc<Agent<C>>,
}

impl<C: Connector> SessionRpc<C> {
    #[must_use]
    pub(crate) fn new(agent: Arc<Agent<C>>) -> Self {
        Self { agent }
    }
}

fn map_domain(e: SessionError) -> ConnectError {
    match e {
        SessionError::TitleRequired => {
            connect_error::field_violation(Field::SessionTitle, Rule::Required)
        }
        SessionError::NotFound => {
            connect_error::not_found(v1::not_found::Resource::Session, String::new())
        }
        SessionError::MessageNotFound => {
            connect_error::not_found(v1::not_found::Resource::Message, String::new())
        }
        SessionError::DirectoryNotFound(directory) => {
            connect_error::not_found(v1::not_found::Resource::Directory, directory)
        }
        SessionError::InvalidBranchPoint | SessionError::Missing(_) | SessionError::Store(_) => {
            connect_error::internal(e.to_string())
        }
    }
}

#[allow(refining_impl_trait)]
impl<C: Connector> service_stub::SessionService for SessionRpc<C> {
    async fn list_sessions(
        &self,
        _ctx: RequestContext,
        _request: ServiceRequest<'_, ListSessionsRequest>,
    ) -> ServiceResult<ListSessionsResponse> {
        let list = self.agent.list_sessions().await.map_err(map_domain)?;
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
        let c = self
            .agent
            .create_session(directory)
            .await
            .map_err(map_domain)?;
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
            .agent
            .rename_session(id, request.title)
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
            .agent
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
        let leaf_id = match request.leaf_id {
            None | Some("") => None,
            Some(id) => Some(parse_id(id)?),
        };
        let c = self
            .agent
            .set_session_leaf(session_id, leaf_id)
            .await
            .map_err(map_agent_error)?;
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
            .agent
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
        self.agent.delete_session(id).await.map_err(map_domain)?;
        Response::ok(DeleteSessionResponse::default())
    }

    async fn get_draft(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, GetDraftRequest>,
    ) -> ServiceResult<GetDraftResponse> {
        let session_id = request.session_id.map(parse_id).transpose()?;
        let text = self.agent.draft(session_id).await.map_err(map_domain)?;
        Response::ok(GetDraftResponse {
            text,
            ..Default::default()
        })
    }

    async fn set_draft(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, SetDraftRequest>,
    ) -> ServiceResult<SetDraftResponse> {
        let session_id = request.session_id.map(parse_id).transpose()?;
        self.agent
            .set_draft(session_id, request.text)
            .await
            .map_err(map_domain)?;
        Response::ok(SetDraftResponse::default())
    }
}
