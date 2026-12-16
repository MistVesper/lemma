use std::path::Path;
use std::sync::Arc;

use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use lemma_core::Connector;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::{
    CreateSessionRequest, CreateSessionResponse, DeleteSessionRequest, DeleteSessionResponse,
    ErrorReason, GetDraftRequest, GetDraftResponse, ListMessagesRequest, ListMessagesResponse,
    ListSessionsRequest, ListSessionsResponse, RenameSessionRequest, RenameSessionResponse,
    SetDraftRequest, SetDraftResponse, SetMessageLabelRequest, SetMessageLabelResponse,
    SetSessionLeafRequest, SetSessionLeafResponse,
};
use lemma_store::session::SessionError;

use crate::agent::{Agent, AgentError};
use crate::rpc::parse_id::parse_id;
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
        SessionError::TitleRequired => lemma_proto::app_error(ErrorReason::TitleRequired),
        SessionError::NotFound => lemma_proto::app_error(ErrorReason::SessionNotFound),
        SessionError::MessageNotFound => lemma_proto::app_error(ErrorReason::MessageNotFound),
        SessionError::DirectoryNotFound(_) => {
            lemma_proto::app_error(ErrorReason::DirectoryNotFound)
        }
        e @ (SessionError::InvalidBranchPoint
        | SessionError::Missing(_)
        | SessionError::Store(_)) => ConnectError::internal(e.to_string()),
    }
}

fn map_leaf_error(e: AgentError) -> ConnectError {
    match e {
        AgentError::SessionBusy => lemma_proto::app_error(ErrorReason::SessionBusy),
        AgentError::SessionNotFound => lemma_proto::app_error(ErrorReason::SessionNotFound),
        AgentError::MessageNotFound => lemma_proto::app_error(ErrorReason::MessageNotFound),
        AgentError::InvalidBranchPoint => lemma_proto::app_error(ErrorReason::InvalidBranchPoint),
        other => ConnectError::internal(other.to_string()),
    }
}

#[allow(refining_impl_trait)]
impl<C: Connector> v1::SessionService for SessionRpc<C> {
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
            .map_err(map_leaf_error)?;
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

#[cfg(test)]
mod tests {
    use connectrpc::ErrorCode;

    use crate::agent::AgentError;

    use super::map_leaf_error;

    #[test]
    fn map_leaf_error_maps_all_variants() {
        assert_eq!(
            map_leaf_error(AgentError::SessionBusy).code,
            ErrorCode::FailedPrecondition
        );
        assert_eq!(
            map_leaf_error(AgentError::SessionNotFound).code,
            ErrorCode::NotFound
        );
        assert_eq!(
            map_leaf_error(AgentError::MessageNotFound).code,
            ErrorCode::NotFound
        );
        assert_eq!(
            map_leaf_error(AgentError::InvalidBranchPoint).code,
            ErrorCode::InvalidArgument
        );
        assert_eq!(
            map_leaf_error(AgentError::Store("boom".to_owned())).code,
            ErrorCode::Internal
        );
    }
}
