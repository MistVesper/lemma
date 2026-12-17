use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use chrono::Utc;
use tokio::fs;
use uuid::Uuid;

use crate::session::item::Session;
use crate::session::session_entry;
use crate::session::session_error::SessionError;
use crate::session::session_log_io::file_stamp;

use super::sessions::{SessionService, upsert_session_row};

type IndexStampRow = (Uuid, i64, i64);

enum LogSync {
    Unchanged,
    Changed(Session, i64, i64),
    Gone,
}

impl SessionService {
    /// Incrementally synchronizes `session_index` against `<data_dir>/sessions/*.jsonl`.
    ///
    /// Unchanged `.jsonl` files matching `(file_size, mtime_ns)` are skipped without
    /// reading them. Torn trailing bytes are physically truncated, incomplete
    /// zero-line logs are deleted, and corrupt logs with malformed lines or a
    /// header id other than the file name are quarantined to
    /// `<id>.jsonl.corrupt-<unix_ts>` with an error log. A log that cannot be
    /// read, truncated, or quarantined is skipped with a warning and keeps its
    /// index row.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when reading the index or the `sessions/` directory
    /// listing, or committing the SQLite index batch, fails.
    pub async fn sync_index(&self) -> Result<(), SessionError> {
        let existing: HashMap<Uuid, (i64, i64)> =
            sqlx::query_as::<_, IndexStampRow>("SELECT id, file_size, mtime_ns FROM session_index")
                .fetch_all(&self.db)
                .await?
                .into_iter()
                .map(|(id, size, mtime)| (id, (size, mtime)))
                .collect();

        let mut read_dir = match fs::read_dir(&self.sessions_dir).await {
            Ok(dir) => dir,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if !existing.is_empty() {
                    sqlx::query("DELETE FROM session_index")
                        .execute(&self.db)
                        .await?;
                }
                return Ok(());
            }
            Err(e) => return Err(SessionError::from(e)),
        };

        let mut seen = HashSet::new();
        let mut upserts: Vec<(Session, i64, i64)> = Vec::new();

        while let Some(entry) = read_dir.next_entry().await? {
            let path = entry.path();
            let Some(file_id) = log_file_id(&path) else {
                continue;
            };
            match sync_log(&path, file_id, existing.get(&file_id).copied()).await {
                Ok(LogSync::Unchanged) => {
                    seen.insert(file_id);
                }
                Ok(LogSync::Changed(session, file_size, mtime_ns)) => {
                    seen.insert(file_id);
                    upserts.push((session, file_size, mtime_ns));
                }
                Ok(LogSync::Gone) => {}
                Err(err) => {
                    tracing::warn!(path = %path.display(), error = %err, "skipped session log");
                    seen.insert(file_id);
                }
            }
        }

        let stale_ids: Vec<Uuid> = existing
            .keys()
            .copied()
            .filter(|id| !seen.contains(id))
            .collect();

        if upserts.is_empty() && stale_ids.is_empty() {
            return Ok(());
        }

        let mut tx = self.db.begin_with("BEGIN IMMEDIATE").await?;
        for id in stale_ids {
            sqlx::query("DELETE FROM session_index WHERE id = ?")
                .bind(id)
                .execute(&mut *tx)
                .await?;
        }
        for (session, file_size, mtime_ns) in &upserts {
            upsert_session_row(&mut *tx, session, *file_size, *mtime_ns).await?;
        }
        tx.commit().await?;
        Ok(())
    }
}

fn log_file_id(path: &Path) -> Option<Uuid> {
    if path.extension().and_then(|ext| ext.to_str()) != Some("jsonl") {
        return None;
    }
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| Uuid::parse_str(stem).ok())
}

async fn sync_log(
    path: &Path,
    expected_id: Uuid,
    indexed: Option<(i64, i64)>,
) -> Result<LogSync, SessionError> {
    let meta = fs::metadata(path).await?;
    if !meta.is_file() {
        return Ok(LogSync::Gone);
    }
    let stamp = file_stamp(&meta);
    if stamp.0 > 0 && indexed == Some(stamp) {
        return Ok(LogSync::Unchanged);
    }
    let raw = fs::read(path).await?;
    let complete = session_entry::complete_len(&raw);
    if complete == 0 {
        fs::remove_file(path).await?;
        return Ok(LogSync::Gone);
    }
    let (file_size, mtime_ns) = if complete < raw.len() {
        truncate_log(path, complete).await?
    } else {
        stamp
    };
    let reason = match session_entry::parse_session_log(&raw[..complete]) {
        Ok(parsed) if parsed.id == expected_id => {
            return Ok(LogSync::Changed(parsed.session(), file_size, mtime_ns));
        }
        Ok(parsed) => format!("header id {} differs from the file name", parsed.id),
        Err(err) => err.to_string(),
    };
    let quarantined = quarantine_corrupt_log(path, expected_id).await?;
    tracing::error!(quarantined = %quarantined.display(), %reason, "session log quarantined");
    Ok(LogSync::Gone)
}

async fn truncate_log(path: &Path, len: usize) -> io::Result<(i64, i64)> {
    let file = fs::OpenOptions::new().write(true).open(path).await?;
    file.set_len(len as u64).await?;
    file.sync_data().await?;
    Ok(file_stamp(&file.metadata().await?))
}

async fn quarantine_corrupt_log(path: &Path, id: Uuid) -> io::Result<PathBuf> {
    let quarantined = path.with_file_name(format!("{id}.jsonl.corrupt-{}", Utc::now().timestamp()));
    fs::rename(path, &quarantined).await?;
    Ok(quarantined)
}
