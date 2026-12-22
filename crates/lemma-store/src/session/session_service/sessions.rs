use std::cmp::Reverse;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use chrono::Utc;
use dunce;
use tokio::fs;
use uuid::Uuid;

use crate::json_file::JsonFile;
use crate::session::item::Session;
use crate::session::session_entry::SessionEntry;
use crate::session::session_error::SessionError;
use crate::session::session_log_io;

use super::drafts::Drafts;
use super::startup_scan;

/// Session domain service over the logs in `<data_dir>/sessions/`, the generated
/// workspaces in `<data_dir>/workspaces/`, and `<data_dir>/drafts.json`.
///
/// Clones share one in-memory session list. Appends to an existing log go through
/// the engine's session handle, the single writer per session, which then lists the
/// result with [`record_append`](Self::record_append).
#[derive(Debug, Clone)]
pub struct SessionService {
    sessions_dir: PathBuf,
    workspaces_dir: PathBuf,
    listed: Arc<Mutex<HashMap<Uuid, Session>>>,
    pub(super) drafts: JsonFile<Drafts>,
}

impl SessionService {
    /// Opens the drafts and lists the session of every log under `data_dir`.
    ///
    /// Torn trailing bytes are truncated and logs without a complete line are
    /// deleted. Logs with malformed lines, another header version, or a header id
    /// other than the file name are renamed to `<id>.jsonl.corrupt-<unix_ts>` with
    /// an error log. A log that cannot be read or renamed is skipped with a warning.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when `drafts.json` cannot be read or parsed or the
    /// `sessions/` directory cannot be listed.
    pub async fn open(data_dir: &Path) -> Result<Self, SessionError> {
        let drafts = JsonFile::open(data_dir.join("drafts.json"))?;
        let sessions_dir = data_dir.join("sessions");
        let listed = startup_scan::scan(&sessions_dir).await?;
        Ok(Self {
            sessions_dir,
            workspaces_dir: data_dir.join("workspaces"),
            listed: Arc::new(Mutex::new(listed)),
            drafts,
        })
    }

    /// Path to `<data_dir>/sessions/<id>.jsonl`.
    #[must_use]
    pub fn log_path(&self, id: Uuid) -> PathBuf {
        self.sessions_dir.join(format!("{id}.jsonl"))
    }

    /// Path to `<data_dir>/workspaces/<id>`, the workspace generated for a session
    /// without a bound directory.
    #[must_use]
    pub fn workspace_path(&self, id: Uuid) -> PathBuf {
        self.workspaces_dir.join(id.to_string())
    }

    /// Lists every session, most recently updated first.
    #[must_use]
    pub fn list_sessions(&self) -> Vec<Session> {
        let mut sessions: Vec<Session> = self.listed().values().cloned().collect();
        sessions.sort_unstable_by_key(|session| Reverse((session.updated_at, session.id)));
        sessions
    }

    /// Finds a session by id.
    #[must_use]
    pub fn find(&self, id: Uuid) -> Option<Session> {
        self.listed().get(&id).cloned()
    }

    /// Creates an empty session by writing the header of `<id>.jsonl`.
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
            version: 2,
            id,
            directory,
            created_at: now,
        };
        session_log_io::write_new_log(&self.sessions_dir, &self.log_path(id), &header).await?;
        self.record_append(&session);
        Ok(session)
    }

    /// Lists `session` as it is after an append to its log.
    pub fn record_append(&self, session: &Session) {
        self.listed().insert(session.id, session.clone());
    }

    /// Permanently deletes a session: its generated workspace, then its draft, then
    /// its log. A failed step leaves the session listed, and deleting it again
    /// finishes the job.
    ///
    /// A directory bound by any session is kept, including one inside the workspace.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when no such session exists and
    /// [`SessionError::Store`] when a step fails.
    pub async fn delete(&self, id: Uuid) -> Result<(), SessionError> {
        let session = self.find(id).ok_or(SessionError::NotFound)?;
        if session.directory.is_none() {
            self.remove_workspace(id).await?;
        }
        self.set_draft(Some(id), "").await?;
        match fs::remove_file(self.log_path(id)).await {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(SessionError::from(e)),
        }
        self.listed().remove(&id);
        Ok(())
    }

    async fn remove_workspace(&self, id: Uuid) -> Result<(), SessionError> {
        let workspace = self.workspace_path(id);
        if !fs::try_exists(&workspace).await? {
            return Ok(());
        }
        let canonical = fs::canonicalize(&workspace).await?;
        if !self.is_bound_within(&canonical) {
            fs::remove_dir_all(&workspace).await?;
        }
        Ok(())
    }

    /// Whether a session is bound to a directory inside the canonical `path`. A stored
    /// directory keeps the Windows verbatim prefix when it has no simplified form.
    fn is_bound_within(&self, path: &Path) -> bool {
        let simplified = dunce::simplified(path);
        self.listed()
            .values()
            .filter_map(|session| session.directory.as_deref().map(Path::new))
            .any(|directory| directory.starts_with(path) || directory.starts_with(simplified))
    }

    fn listed(&self) -> MutexGuard<'_, HashMap<Uuid, Session>> {
        self.listed.lock().unwrap_or_else(PoisonError::into_inner)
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
