use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use dashmap::DashMap;
use sqlx::{SqliteExecutor, SqlitePool};
use tokio::fs;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::blob_store::BlobStore;
use crate::session::Session;
use crate::session_entry::{self, SessionEntry};
use crate::session_error::SessionError;

pub(super) type SessionRow = (
    Uuid,
    String,
    Option<Uuid>,
    Option<String>,
    DateTime<Utc>,
    DateTime<Utc>,
);

/// Session domain service over the `session_index` SQLite table, `.jsonl`
/// session logs under `<data_dir>/sessions/`, and content-addressed binary
/// blobs under `<data_dir>/blobs/`.
#[derive(Debug, Clone)]
pub struct SessionService {
    pub(super) db: SqlitePool,
    pub(super) sessions_dir: PathBuf,
    blobs: BlobStore,
    locks: Arc<DashMap<Uuid, Arc<Mutex<()>>>>,
}

impl SessionService {
    /// Creates the service over `db` and `data_dir` (`sessions/` and `blobs/`).
    #[must_use]
    pub fn new(db: SqlitePool, data_dir: &Path) -> Self {
        Self {
            db,
            sessions_dir: data_dir.join("sessions"),
            blobs: BlobStore::new(data_dir.join("blobs")),
            locks: Arc::default(),
        }
    }

    /// Content-addressed binary blob store for this data directory.
    #[must_use]
    pub fn blobs(&self) -> &BlobStore {
        &self.blobs
    }

    /// Lists every session, most recently updated first.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when the database fails.
    pub async fn list_sessions(&self) -> Result<Vec<Session>, SessionError> {
        let rows = sqlx::query_as::<_, SessionRow>(
            "SELECT id, title, leaf_id, directory, created_at, updated_at
             FROM session_index
             ORDER BY updated_at DESC, id DESC",
        )
        .fetch_all(&self.db)
        .await?;
        Ok(rows.into_iter().map(session_from_row).collect())
    }

    /// Creates an empty session, bound to `directory` when given; writes the
    /// session `.jsonl` header and inserts its `session_index` row.
    ///
    /// # Errors
    ///
    /// [`SessionError::DirectoryNotFound`] when `directory` is not an
    /// absolute path to an existing directory, and
    /// [`SessionError::Store`] when the database or session log fails.
    pub async fn create(&self, directory: Option<&Path>) -> Result<Session, SessionError> {
        let directory = match directory {
            Some(path) => Some(canonical_directory(path).await?),
            None => None,
        };
        let id = Uuid::new_v4();
        let now = Utc::now();
        let session = Session {
            id,
            title: String::new(),
            leaf_id: None,
            directory: directory.clone(),
            created_at: now,
            updated_at: now,
        };
        let header = SessionEntry::Header {
            version: 1,
            id,
            directory,
            created_at: now,
        };
        let lock = self.session_lock(id);
        let _guard = lock.lock().await;
        let mut tx = self.db.begin().await?;
        insert_session_row(&mut *tx, &session).await?;
        session_entry::write_new_log(&self.sessions_dir, &self.session_path(id), &header).await?;
        tx.commit().await?;
        Ok(session)
    }

    /// Finds a session by id.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when the database fails.
    pub async fn find(&self, id: Uuid) -> Result<Option<Session>, SessionError> {
        self.find_unlocked(id).await
    }

    /// Renames a session, appending a `session_info` entry to its log.
    ///
    /// # Errors
    ///
    /// [`SessionError::TitleRequired`] for a blank title,
    /// [`SessionError::NotFound`] when no such session exists, and
    /// [`SessionError::Store`] when the database or session log fails.
    pub async fn rename(&self, id: Uuid, title: &str) -> Result<Session, SessionError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(SessionError::TitleRequired);
        }
        let lock = self.session_lock(id);
        let _guard = lock.lock().await;
        let now = Utc::now();
        let mut tx = self.db.begin().await?;
        let Some(row) = sqlx::query_as::<_, SessionRow>(
            "UPDATE session_index
             SET title = ?, updated_at = ?
             WHERE id = ?
             RETURNING id, title, leaf_id, directory, created_at, updated_at",
        )
        .bind(title)
        .bind(now)
        .bind(id)
        .fetch_optional(&mut *tx)
        .await?
        else {
            return Err(SessionError::NotFound);
        };
        let entry = SessionEntry::SessionInfo {
            title: title.to_owned(),
            updated_at: now,
        };
        session_entry::append_entry(&self.session_path(id), &entry).await?;
        tx.commit().await?;
        Ok(session_from_row(row))
    }

    /// Permanently deletes a session's index row and `.jsonl` log file.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when no such session exists and
    /// [`SessionError::Store`] when the database or filesystem fails.
    pub async fn delete(&self, id: Uuid) -> Result<(), SessionError> {
        let lock = self.session_lock(id);
        let guard = lock.lock().await;
        let result = sqlx::query("DELETE FROM session_index WHERE id = ?")
            .bind(id)
            .execute(&self.db)
            .await?;
        if result.rows_affected() == 0 {
            drop(guard);
            self.locks.remove(&id);
            return Err(SessionError::NotFound);
        }
        match fs::remove_file(self.session_path(id)).await {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(SessionError::from(e)),
        }
        drop(guard);
        self.locks.remove(&id);
        Ok(())
    }

    pub(super) async fn find_unlocked(&self, id: Uuid) -> Result<Option<Session>, SessionError> {
        let row = sqlx::query_as::<_, SessionRow>(
            "SELECT id, title, leaf_id, directory, created_at, updated_at
             FROM session_index
             WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.db)
        .await?;
        Ok(row.map(session_from_row))
    }

    pub(super) fn session_path(&self, id: Uuid) -> PathBuf {
        self.sessions_dir.join(format!("{id}.jsonl"))
    }

    pub(super) fn session_lock(&self, id: Uuid) -> Arc<Mutex<()>> {
        Arc::clone(
            self.locks
                .entry(id)
                .or_insert_with(|| Arc::new(Mutex::new(())))
                .value(),
        )
    }
}

pub(super) async fn insert_session_row<'exec, E: SqliteExecutor<'exec>>(
    executor: E,
    session: &Session,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO session_index (id, title, leaf_id, directory, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(session.id)
    .bind(&session.title)
    .bind(session.leaf_id)
    .bind(&session.directory)
    .bind(session.created_at)
    .bind(session.updated_at)
    .execute(executor)
    .await?;
    Ok(())
}

pub(super) fn session_from_row(
    (id, title, leaf_id, directory, created_at, updated_at): SessionRow,
) -> Session {
    Session {
        id,
        title,
        leaf_id,
        directory,
        created_at,
        updated_at,
    }
}

async fn canonical_directory(path: &Path) -> Result<String, SessionError> {
    let not_found = || SessionError::DirectoryNotFound(path.display().to_string());
    if !path.is_absolute() {
        return Err(not_found());
    }
    let canonical = fs::canonicalize(path).await.map_err(|_| not_found())?;
    let is_dir = fs::metadata(&canonical)
        .await
        .is_ok_and(|metadata| metadata.is_dir());
    if !is_dir {
        return Err(not_found());
    }
    dunce::simplified(&canonical)
        .to_str()
        .map(str::to_owned)
        .ok_or_else(not_found)
}
