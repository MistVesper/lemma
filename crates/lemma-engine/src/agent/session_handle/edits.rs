use std::sync::Arc;

use chrono::Utc;
use lemma_core::wire::SessionSettings;
use lemma_session::{Message as StoredMessage, Session, SessionEntry, SessionError, SessionTree};
use uuid::Uuid;

use crate::agent::agent_error::AgentError;
use crate::agent::session_table::SessionRow;

use super::SessionHandle;

impl SessionHandle {
    /// The messages of the session with its listed row, which belong to the same instant.
    pub(crate) async fn read(&self) -> Result<(SessionTree, SessionRow), SessionError> {
        let mut state = self.state.lock().await;
        let tree = &self.load(&mut state).await?.tree;
        let messages = SessionTree {
            leaf_id: tree.meta().leaf_id,
            messages: tree.messages().to_vec(),
        };
        let row = self.table.find(self.session_id);
        Ok((messages, row.ok_or(SessionError::NotFound)?))
    }

    pub(crate) async fn set_leaf(&self, leaf_id: Option<Uuid>) -> Result<Session, AgentError> {
        let mut state = self.state.lock().await;
        let session = self.load(&mut state).await?;
        if session.run.is_some() {
            return Err(AgentError::SessionBusy);
        }
        if let Some(target_id) = leaf_id {
            session.tree.validate_turn_boundary(target_id)?;
        }
        let updated_at = Utc::now();
        let record = SessionEntry::Leaf {
            leaf_id,
            updated_at,
        };
        self.edit(session, record, |tree| {
            tree.apply_leaf(leaf_id, updated_at);
        })
        .await?;
        Ok(session.tree.meta().clone())
    }

    /// Binds the session to `directories`, which are normalized. A run keeps the directories it
    /// started with, so they change only between runs.
    pub(crate) async fn set_directories(
        &self,
        directories: Vec<String>,
    ) -> Result<Session, AgentError> {
        let mut state = self.state.lock().await;
        let session = self.load(&mut state).await?;
        if session.run.is_some() {
            return Err(AgentError::SessionBusy);
        }
        let updated_at = Utc::now();
        let record = SessionEntry::Directories {
            directories: directories.clone(),
            updated_at,
        };
        self.edit(session, record, |tree| {
            tree.apply_directories(directories, updated_at);
        })
        .await?;
        Ok(session.tree.meta().clone())
    }

    pub(crate) async fn set_message_label(
        &self,
        message_id: Uuid,
        label: &str,
    ) -> Result<Arc<StoredMessage>, SessionError> {
        let mut state = self.state.lock().await;
        let session = self.load(&mut state).await?;
        let Some(index) = session.tree.index_of(message_id) else {
            return Err(SessionError::MessageNotFound);
        };
        let trimmed = label.trim();
        let label = (!trimmed.is_empty()).then(|| trimmed.to_owned());
        let record = SessionEntry::Label {
            target_id: message_id,
            label: label.clone(),
            created_at: Utc::now(),
        };
        let labeled = self
            .edit(session, record, |tree| tree.apply_label(index, label))
            .await?;
        self.table.republish(self.session_id);
        Ok(labeled)
    }

    pub(crate) async fn rename(&self, title: &str) -> Result<Session, SessionError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(SessionError::TitleRequired);
        }
        let mut state = self.state.lock().await;
        let session = self.load(&mut state).await?;
        let record = SessionEntry::SessionInfo {
            title: title.to_owned(),
            updated_at: Utc::now(),
        };
        self.edit(session, record, |tree| tree.apply_rename(title.to_owned()))
            .await?;
        Ok(session.tree.meta().clone())
    }

    /// Stores the session's draft under the session lock, so that a session being deleted
    /// cannot gain a new one.
    pub(crate) async fn set_draft(&self, text: &str) -> Result<(), SessionError> {
        let state = self.state.lock().await;
        state.ensure_present()?;
        let session_id = self.session_id;
        self.sessions.set_draft(Some(session_id), text).await?;
        self.table.set_draft(session_id, text);
        Ok(())
    }

    /// Stores the session's request settings under the session lock, so that a session being
    /// deleted cannot gain new ones.
    pub(crate) async fn set_session_settings(
        &self,
        settings: SessionSettings,
    ) -> Result<(), SessionError> {
        let state = self.state.lock().await;
        state.ensure_present()?;
        self.sessions
            .set_session_settings(Some(self.session_id), settings)
            .await
    }
}
