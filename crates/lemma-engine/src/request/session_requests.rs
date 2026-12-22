use std::path::Path;

use lemma_core::wire::{
    CreateSessionRequest, GetDraftRequest, ListMessagesReply, Message, RenameSessionRequest,
    Session, SetDraftRequest, SetMessageLabelRequest, SetSessionLeafRequest,
};
use lemma_core::{Connector, Failure};
use lemma_store::session::Session as StoredSession;

use crate::projection;
use crate::request::request_failure::{from_agent, from_session, parse_id};

use super::RequestHandler;

impl<C: Connector> RequestHandler<C> {
    pub(super) fn list_sessions(&self) -> Vec<Session> {
        let sessions = self.agent.list_sessions();
        sessions
            .into_iter()
            .map(|session| self.project(session))
            .collect()
    }

    pub(super) async fn create_session(
        &self,
        request: &CreateSessionRequest,
    ) -> Result<Session, Failure> {
        let directory = request.directory.as_deref().map(Path::new);
        let created = self.agent.create_session(directory).await;
        created
            .map(|session| self.project(session))
            .map_err(from_session)
    }

    pub(super) async fn rename_session(
        &self,
        request: &RenameSessionRequest,
    ) -> Result<Session, Failure> {
        let id = parse_id(&request.id)?;
        let renamed = self.agent.rename_session(id, &request.title).await;
        renamed
            .map(|session| self.project(session))
            .map_err(from_session)
    }

    pub(super) async fn list_messages(
        &self,
        session_id: &str,
    ) -> Result<ListMessagesReply, Failure> {
        let id = parse_id(session_id)?;
        let tree = self.agent.list_messages(id).await.map_err(from_session)?;
        Ok(ListMessagesReply {
            messages: tree
                .messages
                .iter()
                .map(|message| projection::message(message))
                .collect(),
            leaf_id: tree.leaf_id.map(|id| id.to_string()),
            active_message_id: self.agent.active_message_id(id).map(|id| id.to_string()),
        })
    }

    pub(super) async fn set_session_leaf(
        &self,
        request: &SetSessionLeafRequest,
    ) -> Result<Session, Failure> {
        let id = parse_id(&request.session_id)?;
        let leaf_id = request.leaf_id.as_deref().map(parse_id).transpose()?;
        let changed = self.agent.set_session_leaf(id, leaf_id).await;
        changed
            .map(|session| self.project(session))
            .map_err(from_agent)
    }

    pub(super) async fn set_message_label(
        &self,
        request: &SetMessageLabelRequest,
    ) -> Result<Message, Failure> {
        let session_id = parse_id(&request.session_id)?;
        let message_id = parse_id(&request.message_id)?;
        let labeled = self
            .agent
            .set_message_label(session_id, message_id, &request.label)
            .await;
        labeled
            .map(|message| projection::message(&message))
            .map_err(from_session)
    }

    pub(super) async fn delete_session(&self, id: &str) -> Result<(), Failure> {
        let deleted = self.agent.delete_session(parse_id(id)?).await;
        deleted.map_err(from_session)
    }

    pub(super) async fn get_draft(&self, request: &GetDraftRequest) -> Result<String, Failure> {
        let session_id = request.session_id.as_deref().map(parse_id).transpose()?;
        Ok(self.agent.draft(session_id).await)
    }

    pub(super) async fn set_draft(&self, request: &SetDraftRequest) -> Result<(), Failure> {
        let session_id = request.session_id.as_deref().map(parse_id).transpose()?;
        let stored = self.agent.set_draft(session_id, &request.text).await;
        stored.map_err(from_session)
    }

    fn project(&self, session: StoredSession) -> Session {
        let active_message_id = self.agent.active_message_id(session.id);
        projection::session(session, active_message_id)
    }
}
