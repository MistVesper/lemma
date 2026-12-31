use std::path::Path;

use lemma_core::Failure;
use lemma_core::wire::{
    CreateSessionRequest, GetDraftRequest, GetSessionSettingsRequest, ListDirectoriesReply,
    ListDirectoriesRequest, ListMessagesReply, Message, RenameSessionRequest, Session,
    SessionSettings, SetDraftRequest, SetMessageLabelRequest, SetSessionDirectoriesRequest,
    SetSessionLeafRequest, SetSessionSettingsRequest,
};
use lemma_session::SessionError;
use uuid::Uuid;

use crate::projection;
use crate::request::request_failure::{
    from_agent, from_host_directory, from_session, from_workspace, parse_id,
};

use super::RequestHandler;

impl RequestHandler {
    pub(super) async fn create_session(
        &self,
        request: &CreateSessionRequest,
    ) -> Result<Session, Failure> {
        let directories = self.agent.normalize_directories(&request.directories).await;
        let directories = directories.map_err(from_workspace)?;
        let created = self
            .agent
            .create_session(directories, request.settings.clone(), self.caller)
            .await;
        self.listed(created.map_err(|error| from_session(&error))?.id)
    }

    pub(super) async fn rename_session(
        &self,
        request: &RenameSessionRequest,
    ) -> Result<Session, Failure> {
        let id = parse_id(&request.id)?;
        let renamed = self.agent.rename_session(id, &request.title).await;
        self.listed(renamed.map_err(|error| from_session(&error))?.id)
    }

    pub(super) async fn list_messages(
        &self,
        session_id: &str,
    ) -> Result<ListMessagesReply, Failure> {
        let read = self.agent.read_session(parse_id(session_id)?).await;
        let (tree, row) = read.map_err(|error| from_session(&error))?;
        Ok(ListMessagesReply {
            messages: tree
                .messages
                .iter()
                .map(|message| projection::message(message))
                .collect(),
            leaf_id: tree.leaf_id.map(|id| id.to_string()),
            active_message_id: row.active_message_id.map(|id| id.to_string()),
            control: projection::session_control(row.controller, self.caller),
            draft: row.draft,
        })
    }

    pub(super) async fn set_session_leaf(
        &self,
        request: &SetSessionLeafRequest,
    ) -> Result<Session, Failure> {
        let id = parse_id(&request.session_id)?;
        let leaf_id = request.leaf_id.as_deref().map(parse_id).transpose()?;
        let changed = self.agent.set_session_leaf(id, leaf_id).await;
        self.listed(changed.map_err(from_agent)?.id)
    }

    pub(super) async fn set_session_directories(
        &self,
        request: &SetSessionDirectoriesRequest,
    ) -> Result<Session, Failure> {
        let id = parse_id(&request.session_id)?;
        let directories = &request.directories;
        let changed = self.agent.set_session_directories(id, directories).await;
        self.listed(changed.map_err(from_agent)?.id)
    }

    pub(super) async fn list_directories(
        &self,
        request: &ListDirectoriesRequest,
    ) -> Result<ListDirectoriesReply, Failure> {
        let path = request.path.as_deref();
        let listed = self.agent.list_directories(path.map(Path::new)).await;
        listed
            .map(projection::directory_list)
            .map_err(|error| from_host_directory(path.unwrap_or_default(), &error))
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
            .map_err(|error| from_session(&error))
    }

    pub(super) async fn delete_session(&self, id: &str) -> Result<(), Failure> {
        let deleted = self.agent.delete_session(parse_id(id)?).await;
        deleted.map_err(|error| from_session(&error))
    }

    pub(super) async fn get_draft(&self, request: &GetDraftRequest) -> Result<String, Failure> {
        let session_id = request.session_id.as_deref().map(parse_id).transpose()?;
        Ok(self.agent.draft(session_id).await)
    }

    pub(super) async fn set_draft(&self, request: &SetDraftRequest) -> Result<(), Failure> {
        let session_id = request.session_id.as_deref().map(parse_id).transpose()?;
        let stored = self.agent.set_draft(session_id, &request.text).await;
        stored.map_err(|error| from_session(&error))
    }

    pub(super) async fn get_session_settings(
        &self,
        request: &GetSessionSettingsRequest,
    ) -> Result<SessionSettings, Failure> {
        let session_id = request.session_id.as_deref().map(parse_id).transpose()?;
        Ok(self.agent.session_settings(session_id).await)
    }

    pub(super) async fn set_session_settings(
        &self,
        request: SetSessionSettingsRequest,
    ) -> Result<(), Failure> {
        let session_id = request.session_id.as_deref().map(parse_id).transpose()?;
        let stored = self
            .agent
            .set_session_settings(session_id, request.settings)
            .await;
        stored.map_err(|error| from_session(&error))
    }

    /// The listed session `id` as the caller sees it.
    pub(super) fn listed(&self, id: Uuid) -> Result<Session, Failure> {
        let row = self.agent.table().find(id).ok_or(SessionError::NotFound);
        row.map(|row| projection::session(row, self.caller))
            .map_err(|error| from_session(&error))
    }
}
