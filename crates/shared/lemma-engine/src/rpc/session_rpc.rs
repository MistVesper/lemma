use std::path::Path;

use buffa::MessageField;
use buffa_types::google::protobuf::Timestamp;
use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use lemma_proto::app_error;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::{
    CreateSessionRequest, CreateSessionResponse, DeleteSessionRequest, DeleteSessionResponse, ErrorReason,
    ListMessagesRequest, ListMessagesResponse, ListSessionsRequest, ListSessionsResponse, Message, MessageStatus,
    RenameSessionRequest, RenameSessionResponse, Session, SetMessageLabelRequest, SetMessageLabelResponse,
    SetSessionLeafRequest, SetSessionLeafResponse, ToolCall, ToolResultMeta,
};
use uuid::Uuid;

use crate::agent::ActiveTurns;
use crate::model::{ContentBlock, Message as CoreMessage, ToolCall as CoreToolCall};
use crate::rpc::parse_id::parse_id;
use crate::session;
use crate::session::{SessionError, SessionService};

#[derive(Debug)]
pub(crate) struct SessionRpc {
    pub(crate) domain: SessionService,
    pub(crate) active_turns: ActiveTurns,
}

impl From<SessionError> for ConnectError {
    fn from(e: SessionError) -> Self {
        match e {
            SessionError::TitleRequired => app_error(ErrorReason::TitleRequired),
            SessionError::NotFound => app_error(ErrorReason::SessionNotFound),
            SessionError::MessageNotFound => app_error(ErrorReason::MessageNotFound),
            SessionError::InvalidBranchPoint => app_error(ErrorReason::InvalidBranchPoint),
            SessionError::DirectoryNotFound(_) => app_error(ErrorReason::DirectoryNotFound),
            SessionError::Missing(_) | SessionError::Store(_) => Self::internal(e.to_string()),
        }
    }
}

#[allow(refining_impl_trait)]
impl v1::SessionService for SessionRpc {
    async fn list_sessions(
        &self,
        _ctx: RequestContext,
        _request: ServiceRequest<'_, ListSessionsRequest>,
    ) -> ServiceResult<ListSessionsResponse> {
        let sessions = self.domain.list_sessions().await?;
        let sessions = sessions.iter().map(|s| session_to_proto(s, self.active_turns.active_turn(s.id))).collect();
        Response::ok(ListSessionsResponse { sessions, ..Default::default() })
    }

    async fn create_session(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, CreateSessionRequest>,
    ) -> ServiceResult<CreateSessionResponse> {
        let created = self.domain.create(request.directory.map(Path::new)).await?;
        let session = session_to_proto(&created, self.active_turns.active_turn(created.id)).into();
        Response::ok(CreateSessionResponse { session, ..Default::default() })
    }

    async fn rename_session(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, RenameSessionRequest>,
    ) -> ServiceResult<RenameSessionResponse> {
        let renamed = self.domain.rename(parse_id(request.id)?, request.title).await?;
        let session = session_to_proto(&renamed, self.active_turns.active_turn(renamed.id)).into();
        Response::ok(RenameSessionResponse { session, ..Default::default() })
    }

    async fn list_messages(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, ListMessagesRequest>,
    ) -> ServiceResult<ListMessagesResponse> {
        let session_id = parse_id(request.session_id)?;
        let tree = self.domain.list_messages(session_id).await?;
        Response::ok(ListMessagesResponse {
            messages: tree.messages.iter().map(message_to_proto).collect(),
            leaf_id: tree.leaf_id.map(|id| id.to_string()),
            active_message_id: self.active_turns.active_turn(session_id).map(|id| id.to_string()),
            ..Default::default()
        })
    }

    async fn set_session_leaf(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, SetSessionLeafRequest>,
    ) -> ServiceResult<SetSessionLeafResponse> {
        let session_id = parse_id(request.session_id)?;
        if self.active_turns.active_turn(session_id).is_some() {
            return Err(app_error(ErrorReason::SessionBusy));
        }
        let leaf_id = match request.leaf_id {
            None | Some("") => None,
            Some(id) => Some(parse_id(id)?),
        };
        let updated = self.domain.set_leaf(session_id, leaf_id).await?;
        Response::ok(SetSessionLeafResponse { session: session_to_proto(&updated, None).into(), ..Default::default() })
    }

    async fn set_message_label(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, SetMessageLabelRequest>,
    ) -> ServiceResult<SetMessageLabelResponse> {
        let (session_id, message_id) = (parse_id(request.session_id)?, parse_id(request.message_id)?);
        let message = self.domain.set_message_label(session_id, message_id, request.label).await?;
        Response::ok(SetMessageLabelResponse { message: message_to_proto(&message).into(), ..Default::default() })
    }

    async fn delete_session(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, DeleteSessionRequest>,
    ) -> ServiceResult<DeleteSessionResponse> {
        self.domain.delete(parse_id(request.id)?).await?;
        Response::ok(DeleteSessionResponse::default())
    }
}

fn session_to_proto(s: &session::Session, active_message_id: Option<Uuid>) -> Session {
    Session {
        id: s.id.to_string(),
        title: s.title.clone(),
        leaf_id: s.leaf_id.map(|id| id.to_string()),
        updated_at: Timestamp::from(s.updated_at).into(),
        directory: s.directory.clone(),
        active_message_id: active_message_id.map(|id| id.to_string()),
        ..Default::default()
    }
}

fn message_to_proto(m: &session::Message) -> Message {
    let thinking = || {
        m.body.content().iter().filter_map(|block| match block {
            ContentBlock::Thinking(thinking) => Some(thinking),
            _ => None,
        })
    };
    let tool_result = match &m.body {
        CoreMessage::ToolResult { tool_call_id, is_error, .. } => MessageField::some(ToolResultMeta {
            tool_call_id: tool_call_id.clone(),
            is_error: *is_error,
            ..Default::default()
        }),
        _ => MessageField::none(),
    };
    let status = match m.status {
        session::MessageStatus::Streaming => MessageStatus::Streaming,
        session::MessageStatus::Aborted => MessageStatus::Aborted,
        session::MessageStatus::Error => MessageStatus::Error,
        session::MessageStatus::Done => MessageStatus::Done,
    };
    Message {
        id: m.id.to_string(),
        parent_id: m.parent_id.map(|id| id.to_string()),
        role: m.role().to_owned(),
        content: m.body.visible_text(),
        thinking: thinking().map(|t| t.thinking.as_str()).collect(),
        thinking_started_at: thinking().find_map(|t| t.started_at).map(Timestamp::from).into(),
        thinking_finished_at: thinking().rev().find_map(|t| t.finished_at).map(Timestamp::from).into(),
        provider_id: m.provider_id.map(|id| id.to_string()).unwrap_or_default(),
        model: m.model.clone().unwrap_or_default(),
        tool_calls: m.body.tool_calls().map(tool_call_to_proto).collect(),
        tool_result,
        status: status.into(),
        error: m.error.clone().unwrap_or_default(),
        label: m.label.clone(),
        created_at: Timestamp::from(m.created_at).into(),
        ..Default::default()
    }
}

fn tool_call_to_proto(call: &CoreToolCall) -> ToolCall {
    ToolCall {
        id: call.id.clone(),
        name: call.name.clone(),
        arguments: serde_json::to_string(&call.arguments).unwrap_or_default(),
        started_at: call.started_at.map(Timestamp::from).into(),
        finished_at: call.finished_at.map(Timestamp::from).into(),
        ..Default::default()
    }
}
