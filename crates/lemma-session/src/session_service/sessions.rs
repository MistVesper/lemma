use std::cmp::Reverse;
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use chrono::Utc;
use lemma_core::wire::SessionSettings;
use lemma_fs::JsonFile;
use tokio::fs;
use uuid::Uuid;

use crate::session::Session;
use crate::session_entry::SessionEntry;
use crate::session_error::SessionError;
use crate::session_log_writer;

use super::drafts::Drafts;
use super::session_settings::StoredSessionSettings;
use super::startup_scan;

/// Session domain service over the logs in `<data_dir>/sessions/`, `<data_dir>/drafts.json`,
/// and `<data_dir>/session_settings.json`.
///
/// Clones share one in-memory session list. Appends to an existing log go through
/// the engine's session handle, the single writer per session, which then lists the
/// result with [`record_append`](Self::record_append).
#[derive(Debug, Clone)]
pub struct SessionService {
    sessions_dir: PathBuf,
    listed: Arc<Mutex<HashMap<Uuid, Session>>>,
    pub(super) drafts: JsonFile<Drafts>,
    pub(super) session_settings: JsonFile<StoredSessionSettings>,
}

impl SessionService {
    /// Opens the drafts and lists the session of every log under `data_dir`,
    /// creating the directory when it is missing.
    ///
    /// Torn trailing bytes are truncated and logs without a complete line are
    /// deleted. Logs with malformed lines, another header version, or a header id
    /// other than the file name are renamed to `<id>.jsonl.corrupt-<unix_ts>` with
    /// an error log. A log that cannot be read or renamed is skipped with a warning.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when `data_dir` cannot be created or resolved,
    /// `drafts.json` cannot be read or parsed, or the `sessions/` directory
    /// cannot be listed.
    pub async fn open(data_dir: &Path) -> Result<Self, SessionError> {
        fs::create_dir_all(data_dir).await?;
        let canonical_data_dir = fs::canonicalize(data_dir).await?;
        let drafts = JsonFile::open(data_dir.join("drafts.json"))?;
        let session_settings = JsonFile::open(data_dir.join("session_settings.json"))?;
        let sessions_dir = dunce::simplified(&canonical_data_dir).join("sessions");
        let listed = startup_scan::scan(&sessions_dir).await?;
        Ok(Self {
            sessions_dir,
            listed: Arc::new(Mutex::new(listed)),
            drafts,
            session_settings,
        })
    }

    /// Path to `<data_dir>/sessions/<id>.jsonl`.
    #[must_use]
    pub fn log_path(&self, id: Uuid) -> PathBuf {
        self.sessions_dir.join(format!("{id}.jsonl"))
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

    /// Whether a session is bound to `directory` or a directory inside it.
    #[must_use]
    pub fn is_bound(&self, directory: &Path) -> bool {
        self.listed()
            .values()
            .flat_map(|session| &session.directories)
            .any(|bound| Path::new(bound).starts_with(directory))
    }

    /// Creates an empty session bound to `directories`, which are canonical, sorted, and without
    /// duplicates, by writing the header of `<id>.jsonl`.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when I/O fails.
    pub async fn create(
        &self,
        directories: Vec<String>,
        settings: Option<SessionSettings>,
    ) -> Result<Session, SessionError> {
        let (id, now) = (Uuid::new_v4(), Utc::now());
        let session = Session {
            id,
            title: String::new(),
            leaf_id: None,
            directories: directories.clone(),
            updated_at: now,
        };
        let header = SessionEntry::Header {
            version: 1,
            id,
            directories,
            created_at: now,
        };
        let log_path = self.log_path(id);
        session_log_writer::write_new_log(&self.sessions_dir, &log_path, &header).await?;
        if let Some(settings) = settings
            && let Err(error) = self.store_initial_settings(id, settings).await
        {
            let _ = fs::remove_file(&log_path).await;
            return Err(error);
        }
        self.record_append(&session);
        Ok(session)
    }

    /// Lists `session` as it is after an append to its log.
    pub fn record_append(&self, session: &Session) {
        self.listed().insert(session.id, session.clone());
    }

    /// Permanently deletes a session's draft, then its log. A failed step leaves the session listed,
    /// and deleting it again finishes the job.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when no such session exists and
    /// [`SessionError::Store`] when a step fails.
    pub async fn delete(&self, id: Uuid) -> Result<(), SessionError> {
        self.find(id).ok_or(SessionError::NotFound)?;
        self.set_draft(Some(id), "").await?;
        self.set_session_settings(Some(id), SessionSettings::default())
            .await?;
        match fs::remove_file(self.log_path(id)).await {
            Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(SessionError::from(e)),
            Ok(()) | Err(_) => {}
        }
        self.listed().remove(&id);
        Ok(())
    }

    fn listed(&self) -> MutexGuard<'_, HashMap<Uuid, Session>> {
        self.listed.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
