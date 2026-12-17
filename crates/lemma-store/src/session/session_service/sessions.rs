use std::io;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use dunce;
use sqlx::{SqliteExecutor, SqlitePool};
use tokio::fs;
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
///
/// Appends to an existing log go through the engine's session handle, the
/// single writer per session, which then records them with
/// [`record_log_append`](Self::record_log_append).
#[derive(Debug, Clone)]
pub struct SessionService {
    pub(super) db: SqlitePool,
    pub(super) sessions_dir: PathBuf,
}

impl SessionService {
    /// Creates the service over `db` and `data_dir` (`sessions/`).
    #[must_use]
    pub fn new(db: DbPool, data_dir: &Path) -> Self {
        Self {
            db: db.0,
            sessions_dir: data_dir.join("sessions"),
        }
    }

    /// Path to `<data_dir>/sessions/<id>.jsonl`.
    #[must_use]
    pub fn log_path(&self, id: Uuid) -> PathBuf {
        self.sessions_dir.join(format!("{id}.jsonl"))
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
        let path = self.log_path(id);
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
        let row = sqlx::query_as::<_, SessionRow>(
            "SELECT id, title, leaf_id, directory, created_at, updated_at FROM session_index WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(&self.db)
        .await?;
        Ok(row.map(session_from_row))
    }

    /// Permanently deletes a session's `.jsonl` log file first, then removes its
    /// `session_index` row so an interrupted delete never resurrects on restart.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when no such session exists and
    /// [`SessionError::Store`] when the filesystem or database fails.
    pub async fn delete(&self, id: Uuid) -> Result<(), SessionError> {
        if self.find(id).await?.is_none() {
            return Err(SessionError::NotFound);
        }
        match fs::remove_file(self.log_path(id)).await {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(SessionError::from(e)),
        }
        sqlx::query("DELETE FROM session_index WHERE id = ?")
            .bind(id)
            .execute(&self.db)
            .await?;
        Ok(())
    }

    /// Writes `session`'s title, active leaf, and `updated_at` with the log's
    /// `(file_size, mtime_ns)` stamp to `session_index` after an append to its `.jsonl` log.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when the database fails.
    pub async fn record_log_append(
        &self,
        session: &Session,
        file_size: i64,
        mtime_ns: i64,
    ) -> Result<(), SessionError> {
        sqlx::query(
            "UPDATE session_index
             SET title = ?, leaf_id = ?, updated_at = ?, file_size = ?, mtime_ns = ?
             WHERE id = ?",
        )
        .bind(&session.title)
        .bind(session.leaf_id)
        .bind(session.updated_at)
        .bind(file_size)
        .bind(mtime_ns)
        .bind(session.id)
        .execute(&self.db)
        .await?;
        Ok(())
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
    let canonical = fs::canonicalize(path).await.map_err(|_| not_found())?;
    let is_dir = fs::metadata(&canonical)
        .await
        .is_ok_and(|meta| meta.is_dir());
    if !is_dir {
        return Err(not_found());
    }
    dunce::simplified(&canonical)
        .to_str()
        .map(str::to_owned)
        .ok_or_else(not_found)
}
