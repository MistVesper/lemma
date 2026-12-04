use std::path::Path;

use chrono::Utc;
use sqlx::SqlitePool;
use sqlx::types::Json;
use tokio::fs;
use uuid::Uuid;

use crate::model::{ApiFormat, Message as CoreMessage};
use crate::session::tree::Tree;
use crate::session::{
    BranchTarget, LastModel, Message, MessageStatus, MessageUpdate, Session, SessionError, SessionTree,
};

const MESSAGES: &str = "SELECT * FROM messages WHERE session_id = ? ORDER BY created_at ASC, id ASC";

/// The `sessions` and `messages` tables; clones share one pool.
#[derive(Debug, Clone)]
pub struct SessionService {
    db: SqlitePool,
}

impl SessionService {
    pub fn new(db: SqlitePool) -> Self {
        Self { db }
    }

    /// Most recently updated first.
    pub async fn list_sessions(&self) -> Result<Vec<Session>, SessionError> {
        Ok(sqlx::query_as("SELECT * FROM sessions ORDER BY updated_at DESC, id DESC").fetch_all(&self.db).await?)
    }

    /// Binds the session to the canonical path of `directory`, an absolute path to an existing directory.
    pub async fn create(&self, directory: Option<&Path>) -> Result<Session, SessionError> {
        let directory = if let Some(path) = directory { Some(canonical_directory(path).await?) } else { None };
        let now = Utc::now();
        let query = sqlx::query_as(
            "INSERT INTO sessions (id, title, directory, created_at, updated_at) VALUES (?, '', ?, ?, ?) RETURNING *",
        );
        Ok(query.bind(Uuid::new_v4()).bind(directory).bind(now).bind(now).fetch_one(&self.db).await?)
    }

    pub async fn find(&self, id: Uuid) -> Result<Option<Session>, SessionError> {
        Ok(sqlx::query_as("SELECT * FROM sessions WHERE id = ?").bind(id).fetch_optional(&self.db).await?)
    }

    pub async fn rename(&self, id: Uuid, title: &str) -> Result<Session, SessionError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(SessionError::TitleRequired);
        }
        let query = sqlx::query_as("UPDATE sessions SET title = ?, updated_at = ? WHERE id = ? RETURNING *");
        query.bind(title).bind(Utc::now()).bind(id).fetch_optional(&self.db).await?.ok_or(SessionError::NotFound)
    }

    /// Deletes the session with its messages.
    pub async fn delete(&self, id: Uuid) -> Result<(), SessionError> {
        let deleted = sqlx::query("DELETE FROM sessions WHERE id = ?").bind(id).execute(&self.db).await?;
        if deleted.rows_affected() == 0 { Err(SessionError::NotFound) } else { Ok(()) }
    }

    /// Moves the active leaf to a turn boundary, or clears it.
    pub async fn set_leaf(&self, id: Uuid, leaf_id: Option<Uuid>) -> Result<Session, SessionError> {
        self.find(id).await?.ok_or(SessionError::NotFound)?;
        if let Some(target) = leaf_id {
            Tree::new(&self.all_messages(id).await?).check_turn_boundary(target)?;
        }
        let query = sqlx::query_as("UPDATE sessions SET leaf_id = ?, updated_at = ? WHERE id = ? RETURNING *");
        query.bind(leaf_id).bind(Utc::now()).bind(id).fetch_optional(&self.db).await?.ok_or(SessionError::NotFound)
    }

    pub async fn update_leaf(&self, id: Uuid, leaf_id: Uuid) -> Result<(), SessionError> {
        let query = sqlx::query("UPDATE sessions SET leaf_id = ?, updated_at = ? WHERE id = ?");
        query.bind(leaf_id).bind(Utc::now()).bind(id).execute(&self.db).await?;
        Ok(())
    }

    pub async fn update_last_model(&self, id: Uuid, last_model: LastModel) -> Result<(), SessionError> {
        let query = sqlx::query("UPDATE sessions SET last_model = ?, updated_at = ? WHERE id = ?");
        query.bind(Json(last_model)).bind(Utc::now()).bind(id).execute(&self.db).await?;
        Ok(())
    }

    pub async fn append_message(&self, entry: Message) -> Result<(), SessionError> {
        sqlx::query(
            "INSERT INTO messages (id, session_id, parent_id, body, status, error, provider_id, model, api_format, label,
             created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(entry.id)
        .bind(entry.session_id)
        .bind(entry.parent_id)
        .bind(Json(entry.body))
        .bind(entry.status)
        .bind(entry.error)
        .bind(entry.provider_id)
        .bind(entry.model)
        .bind(entry.api_format)
        .bind(entry.label)
        .bind(entry.created_at)
        .bind(entry.updated_at)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    /// Settles a streaming placeholder.
    pub async fn update_message(&self, id: Uuid, update: MessageUpdate) -> Result<(), SessionError> {
        let MessageUpdate { body, status, error } = update;
        let query = sqlx::query("UPDATE messages SET body = ?, status = ?, error = ?, updated_at = ? WHERE id = ?");
        query.bind(Json(body)).bind(status).bind(error).bind(Utc::now()).bind(id).execute(&self.db).await?;
        Ok(())
    }

    /// Oldest first.
    pub async fn all_messages(&self, session_id: Uuid) -> Result<Vec<Message>, SessionError> {
        Ok(sqlx::query_as(MESSAGES).bind(session_id).fetch_all(&self.db).await?)
    }

    /// The parent of a new turn under `target` and the API format of its nearest assistant ancestor.
    pub async fn resolve_branch_parent(
        &self,
        session_id: Uuid,
        target: BranchTarget,
    ) -> Result<(Session, Option<Uuid>, Option<ApiFormat>), SessionError> {
        let session = self.find(session_id).await?.ok_or(SessionError::NotFound)?;
        let entries = self.all_messages(session_id).await?;
        let tree = Tree::new(&entries);
        let parent_id = match target {
            BranchTarget::ActiveLeaf => {
                if let Some(leaf) = session.leaf_id
                    && tree.get(leaf)?.status == MessageStatus::Streaming
                {
                    return Err(SessionError::InvalidBranchPoint);
                }
                session.leaf_id
            }
            BranchTarget::Root => None,
            BranchTarget::Message(id) => {
                tree.check_turn_boundary(id)?;
                Some(id)
            }
        };
        for entry in tree.ancestry(parent_id) {
            let entry = entry?;
            if matches!(entry.body, CoreMessage::Assistant { .. }) {
                return Ok((session, parent_id, entry.api_format));
            }
        }
        Ok((session, parent_id, None))
    }

    /// The active leaf and every message, oldest first, read in one transaction.
    pub async fn list_messages(&self, session_id: Uuid) -> Result<SessionTree, SessionError> {
        let mut tx = self.db.begin().await?;
        let query = sqlx::query_scalar("SELECT leaf_id FROM sessions WHERE id = ?");
        let leaf_id = query.bind(session_id).fetch_optional(&mut *tx).await?.ok_or(SessionError::NotFound)?;
        let messages = sqlx::query_as(MESSAGES).bind(session_id).fetch_all(&mut *tx).await?;
        tx.commit().await?;
        Ok(SessionTree { leaf_id, messages })
    }

    /// Sets the trimmed label of a message in `session_id`; a blank label clears it.
    pub async fn set_message_label(
        &self,
        session_id: Uuid,
        message_id: Uuid,
        label: &str,
    ) -> Result<Message, SessionError> {
        let label = Some(label.trim()).filter(|label| !label.is_empty());
        let query =
            sqlx::query_as("UPDATE messages SET label = ?, updated_at = ? WHERE id = ? AND session_id = ? RETURNING *");
        let message = query.bind(label).bind(Utc::now()).bind(message_id).bind(session_id).fetch_optional(&self.db);
        message.await?.ok_or(SessionError::MessageNotFound)
    }
}

async fn canonical_directory(path: &Path) -> Result<String, SessionError> {
    if path.is_absolute()
        && let Ok(canonical) = fs::canonicalize(path).await
        && fs::metadata(&canonical).await.is_ok_and(|metadata| metadata.is_dir())
        && let Some(canonical) = dunce::simplified(&canonical).to_str()
    {
        return Ok(canonical.to_owned());
    }
    Err(SessionError::DirectoryNotFound(path.display().to_string()))
}
