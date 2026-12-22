use std::sync::Arc;

use chrono::Utc;
use lemma_store::session::{Message as StoredMessage, Session, SessionEntry, SessionError};
use uuid::Uuid;

use crate::agent::agent_error::AgentError;
use crate::agent::session_tree::SessionTree;

use super::SessionHandle;

impl<A> SessionHandle<A> {
    pub(crate) async fn list_messages(&self) -> Result<SessionTree, SessionError> {
        let mut state = self.state.lock().await;
        let tree = &self.load(&mut state).await?.tree;
        Ok(SessionTree {
            leaf_id: tree.meta.leaf_id,
            messages: tree.messages.clone(),
        })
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
        self.save(session, &[record], |tree| {
            tree.apply_leaf(leaf_id, updated_at);
        })
        .await?;
        Ok(session.tree.meta.clone())
    }

    pub(crate) async fn set_message_label(
        &self,
        message_id: Uuid,
        label: &str,
    ) -> Result<Arc<StoredMessage>, SessionError> {
        let mut state = self.state.lock().await;
        let session = self.load(&mut state).await?;
        let Some(&index) = session.tree.index_by_id.get(&message_id) else {
            return Err(SessionError::MessageNotFound);
        };
        let trimmed = label.trim();
        let label = (!trimmed.is_empty()).then(|| trimmed.to_owned());
        let created_at = Utc::now();
        let record = SessionEntry::Label {
            target_id: message_id,
            label: label.clone(),
            created_at,
        };
        self.save(session, &[record], |tree| {
            tree.apply_label(index, label, created_at)
        })
        .await
    }

    pub(crate) async fn rename(&self, title: &str) -> Result<Session, SessionError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(SessionError::TitleRequired);
        }
        let mut state = self.state.lock().await;
        let session = self.load(&mut state).await?;
        let updated_at = Utc::now();
        let record = SessionEntry::SessionInfo {
            title: title.to_owned(),
            updated_at,
        };
        self.save(session, &[record], |tree| {
            tree.apply_rename(title.to_owned(), updated_at);
        })
        .await?;
        Ok(session.tree.meta.clone())
    }

    /// Stores the session's draft under the session lock, so that a session being deleted
    /// cannot gain a new one.
    pub(crate) async fn set_draft(&self, text: &str) -> Result<(), SessionError> {
        let _state = self.state.lock().await;
        self.sessions.set_draft(Some(self.session_id), text).await
    }
}
