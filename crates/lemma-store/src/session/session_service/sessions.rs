use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{DateTime, Utc};
use dashmap::DashMap;
use dunce;
use sqlx::{SqliteExecutor, SqlitePool};
use tokio::fs;
use tokio::sync::Mutex;
use tokio::task;
use uuid::Uuid;

use crate::db::DbPool;
use crate::session::item::Session;
use crate::session::session_entry::SessionEntry;
use crate::session::session_error::SessionError;
use crate::session::session_log_io;

pub(super) type SessionRow = (
    Uuid,
    String,
    Option<Uuid>,
    Option<String>,
    DateTime<Utc>,
    DateTime<Utc>,
);

/// Session domain service over the `session_index` SQLite table and `.jsonl`
/// session logs under `<data_dir>/sessions/`.
#[derive(Debug, Clone)]
pub struct SessionService {
    pub(super) db: SqlitePool,
    pub(super) sessions_dir: PathBuf,
    locks: Arc<DashMap<Uuid, Arc<Mutex<()>>>>,
}

impl SessionService {
    /// Creates the service over `db` and `data_dir` (`sessions/`).
    #[must_use]
    pub fn new(db: DbPool, data_dir: &Path) -> Self {
        Self {
            db: db.0,
            sessions_dir: data_dir.join("sessions"),
            locks: Arc::default(),
        }
    }

    /// Path to `<data_dir>/sessions/<id>.jsonl`.
    #[must_use]
    pub fn log_path(&self, id: Uuid) -> PathBuf {
        self.session_path(id)
    }

    /// Lists every session, most recently updated first.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when the database fails.
    pub async fn list_sessions(&self) -> Result<Vec<Session>, SessionError> {
        let rows = sqlx::query_as::<_, SessionRow>(
            "SELECT id, title, leaf_id, directory, created_at, updated_at FROM session_index ORDER BY updated_at DESC, id DESC",
        )
        .fetch_all(&self.db)
        .await?;
        Ok(rows.into_iter().map(session_from_row).collect())
    }

    /// Creates an empty session, writing `<id>.jsonl` outside the SQLite
    /// transaction before inserting its `session_index` row.
    ///
    /// # Errors
    ///
    /// [`SessionError::DirectoryNotFound`] when `directory` is not an
    /// absolute path to an existing directory, and [`SessionError::Store`] when I/O fails.
    pub async fn create(&self, directory: Option<&Path>) -> Result<Session, SessionError> {
        let directory = match directory {
            Some(path) => Some(canonical_directory(path).await?),
            None => None,
        };
        let (id, now) = (Uuid::new_v4(), Utc::now());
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
        let path = self.session_path(id);
        let (file_size, mtime_ns) =
            session_log_io::write_new_log(&self.sessions_dir, &path, &header).await?;
        if let Err(err) = upsert_session_row(&self.db, &session, file_size, mtime_ns).await {
            let _ = fs::remove_file(&path).await;
            return Err(SessionError::from(err));
        }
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

    /// Renames a session, appending `session_info` to `<id>.jsonl` outside SQLite
    /// transactions before updating `session_index`.
    ///
    /// # Errors
    ///
    /// [`SessionError::TitleRequired`] for a blank title, [`SessionError::NotFound`]
    /// when missing, and [`SessionError::Store`] when I/O fails.
    pub async fn rename(&self, id: Uuid, title: &str) -> Result<Session, SessionError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(SessionError::TitleRequired);
        }
        let lock = self.session_lock(id);
        let _guard = lock.lock().await;
        let mut current = self
            .find_unlocked(id)
            .await?
            .ok_or(SessionError::NotFound)?;
        let now = Utc::now();
        let entry = SessionEntry::SessionInfo {
            title: title.to_owned(),
            updated_at: now,
        };
        let (file_size, mtime_ns) =
            session_log_io::append_entry(&self.session_path(id), &entry).await?;
        let updated = sqlx::query(
            "UPDATE session_index SET title = ?, updated_at = ?, file_size = ?, mtime_ns = ? WHERE id = ?",
        )
        .bind(title)
        .bind(now)
        .bind(file_size)
        .bind(mtime_ns)
        .bind(id)
        .execute(&self.db)
        .await?;
        if updated.rows_affected() == 0 {
            return Err(SessionError::NotFound);
        }
        current.title = title.to_owned();
        current.updated_at = now;
        Ok(current)
    }

    /// Permanently deletes a session's `.jsonl` log file first, then removes its
    /// `session_index` row so an interrupted delete never resurrects on restart.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when no such session exists and
    /// [`SessionError::Store`] when the filesystem or database fails.
    pub async fn delete(&self, id: Uuid) -> Result<(), SessionError> {
        let lock = self.session_lock(id);
        let guard = lock.lock().await;
        if self.find_unlocked(id).await?.is_none() {
            drop(guard);
            self.locks.remove(&id);
            return Err(SessionError::NotFound);
        }
        match fs::remove_file(self.session_path(id)).await {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(SessionError::from(e)),
        }
        let result = sqlx::query("DELETE FROM session_index WHERE id = ?")
            .bind(id)
            .execute(&self.db)
            .await?;
        drop(guard);
        self.locks.remove(&id);
        if result.rows_affected() == 0 {
            return Err(SessionError::NotFound);
        }
        Ok(())
    }

    /// Updates `session_index` metadata after an external handle appends to `<id>.jsonl`.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when the database fails.
    pub async fn record_log_append(
        &self,
        id: Uuid,
        leaf_id: Option<Uuid>,
        updated_at: DateTime<Utc>,
        file_size: i64,
        mtime_ns: i64,
    ) -> Result<(), SessionError> {
        sqlx::query(
            "UPDATE session_index
             SET leaf_id = ?, updated_at = ?, file_size = ?, mtime_ns = ?
             WHERE id = ?",
        )
        .bind(leaf_id)
        .bind(updated_at)
        .bind(file_size)
        .bind(mtime_ns)
        .bind(id)
        .execute(&self.db)
        .await?;
        Ok(())
    }

    pub(super) async fn find_unlocked(&self, id: Uuid) -> Result<Option<Session>, SessionError> {
        let row = sqlx::query_as::<_, SessionRow>(
            "SELECT id, title, leaf_id, directory, created_at, updated_at FROM session_index WHERE id = ?",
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

pub(super) async fn upsert_session_row<'exec, E: SqliteExecutor<'exec>>(
    executor: E,
    session: &Session,
    file_size: i64,
    mtime_ns: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO session_index (id, title, leaf_id, directory, created_at, updated_at, file_size, mtime_ns)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)
         ON CONFLICT (id) DO UPDATE SET
             title = excluded.title, leaf_id = excluded.leaf_id, directory = excluded.directory,
             created_at = excluded.created_at, updated_at = excluded.updated_at,
             file_size = excluded.file_size, mtime_ns = excluded.mtime_ns",
    )
    .bind(session.id)
    .bind(&session.title)
    .bind(session.leaf_id)
    .bind(&session.directory)
    .bind(session.created_at)
    .bind(session.updated_at)
    .bind(file_size)
    .bind(mtime_ns)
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
    let meta = fs::metadata(path).await.map_err(|_| not_found())?;
    if !meta.is_dir() {
        return Err(not_found());
    }
    let path_buf = path.to_path_buf();
    let canonical = task::spawn_blocking(move || dunce::canonicalize(&path_buf))
        .await
        .map_err(|e| SessionError::Store(e.to_string()))?
        .map_err(|_| not_found())?;
    Ok(canonical.to_string_lossy().into_owned())
}
