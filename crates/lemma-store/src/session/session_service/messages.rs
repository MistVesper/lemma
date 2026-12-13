use std::collections::HashMap;

use chrono::Utc;
use tokio::fs;
use uuid::Uuid;

use lemma_core::{ApiFormat, Message as CoreMessage};

use crate::session::item::Session;
use crate::session::message::Message;
use crate::session::session_entry::SessionEntry;
use crate::session::session_error::SessionError;
use crate::session::session_log_io;
use crate::session::tree;

use super::session_tree::{BranchTarget, SessionTree};
use super::sessions::SessionService;

impl SessionService {
    /// Sets the active leaf of a session after validating the target boundary
    /// and appending a `leaf` entry to `<id>.jsonl`.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when no such session exists,
    /// [`SessionError::MessageNotFound`] when `leaf_id` is absent from the
    /// session, [`SessionError::InvalidBranchPoint`] when `leaf_id` cannot
    /// serve as a turn boundary, and [`SessionError::Store`] when the store
    /// fails.
    pub async fn set_leaf(&self, id: Uuid, leaf_id: Option<Uuid>) -> Result<Session, SessionError> {
        let lock = self.session_lock(id);
        let _guard = lock.lock().await;
        let mut current = self
            .find_unlocked(id)
            .await?
            .ok_or(SessionError::NotFound)?;
        let path = self.session_path(id);
        if let Some(target_id) = leaf_id {
            let entries = session_log_io::read_messages(&path).await?;
            tree::is_valid_turn_boundary(target_id, &entries)?;
        }
        let now = Utc::now();
        let entry = SessionEntry::Leaf {
            leaf_id,
            updated_at: now,
        };
        let (file_size, mtime_ns) = session_log_io::append_entry(&path, &entry).await?;
        let updated = sqlx::query(
            "UPDATE session_index
             SET leaf_id = ?, updated_at = ?, file_size = ?, mtime_ns = ?
             WHERE id = ?",
        )
        .bind(leaf_id)
        .bind(now)
        .bind(file_size)
        .bind(mtime_ns)
        .bind(id)
        .execute(&self.db)
        .await?;
        if updated.rows_affected() == 0 {
            return Err(SessionError::NotFound);
        }
        current.leaf_id = leaf_id;
        current.updated_at = now;
        Ok(current)
    }

    /// Moves the active leaf of a session in `session_index`.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when the database fails.
    pub async fn update_leaf(&self, id: Uuid, leaf_id: Uuid) -> Result<(), SessionError> {
        let lock = self.session_lock(id);
        let _guard = lock.lock().await;
        let (file_size, mtime_ns) = fs::metadata(self.session_path(id))
            .await
            .map_or((0, 0), |m| session_log_io::file_stamp(&m));
        self.record_log_append(id, Some(leaf_id), Utc::now(), file_size, mtime_ns)
            .await
    }

    /// Appends a settled message node to the session's `.jsonl` log.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when writing to the session log fails.
    pub async fn append_message(&self, entry: Message) -> Result<(i64, i64), SessionError> {
        let lock = self.session_lock(entry.session_id);
        let _guard = lock.lock().await;
        let record = SessionEntry::Message {
            id: entry.id,
            parent_id: entry.parent_id,
            body: Box::new(entry.body),
            status: entry.status,
            error: entry.error,
            provider_id: entry.provider_id,
            model: entry.model,
            api_format: entry.api_format.map(|format| format.as_str().to_owned()),
            created_at: entry.created_at,
        };
        session_log_io::append_entry(&self.session_path(entry.session_id), &record).await
    }

    /// Retrieves every message of a session from its `.jsonl` log, in append
    /// order with projected labels.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when reading or parsing the session log fails.
    pub async fn all_messages(&self, session_id: Uuid) -> Result<Vec<Message>, SessionError> {
        let lock = self.session_lock(session_id);
        let _guard = lock.lock().await;
        session_log_io::read_messages(&self.session_path(session_id)).await
    }

    /// Resolves the parent message id and inherited assistant API format for
    /// starting or branching a turn.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when no such session exists,
    /// [`SessionError::MessageNotFound`] when `BranchTarget::Message` names a
    /// message absent from the session, [`SessionError::InvalidBranchPoint`]
    /// when the target is not a valid turn boundary, [`SessionError::Missing`]
    /// when a tree ancestor is absent, and [`SessionError::Store`] when the
    /// store fails.
    pub async fn resolve_branch_parent(
        &self,
        session_id: Uuid,
        target: BranchTarget,
    ) -> Result<(Session, Option<Uuid>, Option<ApiFormat>), SessionError> {
        let lock = self.session_lock(session_id);
        let _guard = lock.lock().await;
        let session = self
            .find_unlocked(session_id)
            .await?
            .ok_or(SessionError::NotFound)?;
        let entries = session_log_io::read_messages(&self.session_path(session_id)).await?;
        let parent_id = match target {
            BranchTarget::ActiveLeaf => {
                if let Some(id) = session.leaf_id {
                    if !entries.iter().any(|entry| entry.id == id) {
                        return Err(SessionError::Missing(format!("node {id} missing in tree")));
                    }
                    tree::is_valid_turn_boundary(id, &entries)?;
                }
                session.leaf_id
            }
            BranchTarget::Root => None,
            BranchTarget::Message(id) => {
                tree::is_valid_turn_boundary(id, &entries)?;
                Some(id)
            }
        };
        let api_format = nearest_assistant_api_format(parent_id, &entries)?;
        Ok((session, parent_id, api_format))
    }

    /// Loads the session's active leaf id from `session_index` and every
    /// message from its `.jsonl` log.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when no such session exists and
    /// [`SessionError::Store`] when the database or session log fails.
    pub async fn list_messages(&self, session_id: Uuid) -> Result<SessionTree, SessionError> {
        let lock = self.session_lock(session_id);
        let _guard = lock.lock().await;
        let Some((leaf_id,)) =
            sqlx::query_as::<_, (Option<Uuid>,)>("SELECT leaf_id FROM session_index WHERE id = ?")
                .bind(session_id)
                .fetch_optional(&self.db)
                .await?
        else {
            return Err(SessionError::NotFound);
        };
        let messages = session_log_io::read_messages(&self.session_path(session_id)).await?;
        Ok(SessionTree { leaf_id, messages })
    }

    /// Sets or clears a branch label on a message belonging to `session_id`
    /// by appending a `label` entry outside SQLite transactions before updating `session_index`.
    ///
    /// # Errors
    ///
    /// [`SessionError::MessageNotFound`] when no message in `session_id` has
    /// `message_id`, and [`SessionError::Store`] when the session log or database fails.
    pub async fn set_message_label(
        &self,
        session_id: Uuid,
        message_id: Uuid,
        label: &str,
    ) -> Result<Message, SessionError> {
        let lock = self.session_lock(session_id);
        let _guard = lock.lock().await;
        let path = self.session_path(session_id);
        let messages = session_log_io::read_messages(&path).await?;
        let Some(mut target) = messages.into_iter().find(|m| m.id == message_id) else {
            return Err(SessionError::MessageNotFound);
        };
        let trimmed = label.trim();
        let next_label = (!trimmed.is_empty()).then(|| trimmed.to_owned());
        let now = Utc::now();
        let record = SessionEntry::Label {
            target_id: message_id,
            label: next_label.clone(),
            created_at: now,
        };
        let (file_size, mtime_ns) = session_log_io::append_entry(&path, &record).await?;
        sqlx::query(
            "UPDATE session_index
             SET updated_at = ?, file_size = ?, mtime_ns = ?
             WHERE id = ?",
        )
        .bind(now)
        .bind(file_size)
        .bind(mtime_ns)
        .bind(session_id)
        .execute(&self.db)
        .await?;
        target.label = next_label;
        Ok(target)
    }
}

fn nearest_assistant_api_format(
    start_id: Option<Uuid>,
    entries: &[Message],
) -> Result<Option<ApiFormat>, SessionError> {
    let by_id: HashMap<_, _> = entries.iter().map(|entry| (entry.id, entry)).collect();
    let mut current = start_id;
    while let Some(id) = current {
        let Some(entry) = by_id.get(&id) else {
            return Err(SessionError::Missing(format!("node {id} missing in tree")));
        };
        if matches!(&entry.body, CoreMessage::Assistant { .. }) {
            return Ok(entry.api_format);
        }
        current = entry.parent_id;
    }
    Ok(None)
}
