use std::collections::{HashMap, HashSet};
use std::io;
use std::path::Path;

use chrono::Utc;
use tokio::fs;
use uuid::Uuid;

use crate::session::item::Session;
use crate::session::session_entry::{self, ParsedSessionLog};
use crate::session::session_error::SessionError;
use crate::session::session_log_io::{file_stamp, truncate_incomplete_tail};
use crate::session::tree;

use super::sessions::{SessionService, upsert_session_row};

type IndexStampRow = (Uuid, Option<Uuid>, i64, i64);

impl SessionService {
    /// Incrementally synchronizes `session_index` against `<data_dir>/sessions/*.jsonl`.
    ///
    /// Unchanged `.jsonl` files matching `(file_size, mtime_ns)` are skipped without
    /// calling `open()`. Torn trailing bytes are physically truncated, incomplete
    /// zero-line logs are deleted, and corrupt logs with malformed middle lines are
    /// quarantined to `<id>.jsonl.corrupt-<unix_ts>` so startup continues cleanly.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when reading the `sessions/` directory metadata or
    /// committing the SQLite index batch fails.
    pub async fn sync_index(&self) -> Result<(), SessionError> {
        let existing: HashMap<Uuid, (Option<Uuid>, i64, i64)> = sqlx::query_as::<_, IndexStampRow>(
            "SELECT id, leaf_id, file_size, mtime_ns FROM session_index",
        )
        .fetch_all(&self.db)
        .await?
        .into_iter()
        .map(|(id, leaf, size, mtime)| (id, (leaf, size, mtime)))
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
            if path.extension().and_then(|ext| ext.to_str()) != Some("jsonl") {
                continue;
            }
            let Some(file_id) = path
                .file_stem()
                .and_then(|s| s.to_str())
                .and_then(|s| Uuid::parse_str(s).ok())
            else {
                continue;
            };
            let meta = entry.metadata().await?;
            if !meta.is_file() {
                continue;
            }
            let (size, mtime) = file_stamp(&meta);
            if let Some(&(_, prev_size, prev_mtime)) = existing.get(&file_id)
                && size > 0
                && prev_size == size
                && prev_mtime == mtime
            {
                seen.insert(file_id);
                continue;
            }

            let Some((parsed, final_size, final_mtime)) = sync_one_log(&path, file_id).await?
            else {
                continue;
            };
            seen.insert(parsed.id);
            let resolved_leaf = match parsed.leaf_id {
                None => None,
                Some(id)
                    if tree::is_valid_turn_boundary(id, &parsed.messages).is_ok()
                        || !tree::unclosed_turn_actions(&parsed.messages, Some(id)).is_empty() =>
                {
                    Some(id)
                }
                Some(_) => parsed.messages.last().map(|m| m.id),
            };
            upserts.push((
                Session {
                    id: parsed.id,
                    title: parsed.title,
                    leaf_id: resolved_leaf,
                    directory: parsed.directory,
                    created_at: parsed.created_at,
                    updated_at: parsed.updated_at,
                },
                final_size,
                final_mtime,
            ));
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

async fn sync_one_log(
    path: &Path,
    expected_id: Uuid,
) -> Result<Option<(ParsedSessionLog, i64, i64)>, SessionError> {
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .await?;
    let valid_len = truncate_incomplete_tail(&mut file).await?;
    if valid_len == 0 {
        drop(file);
        fs::remove_file(path).await?;
        return Ok(None);
    }
    let meta = file.metadata().await?;
    let (final_size, final_mtime) = file_stamp(&meta);
    drop(file);

    let raw = fs::read(path).await?;
    match session_entry::parse_session_log(&raw) {
        Ok(parsed) if parsed.id == expected_id => Ok(Some((parsed, final_size, final_mtime))),
        _ => {
            quarantine_corrupt_log(path).await?;
            Ok(None)
        }
    }
}

async fn quarantine_corrupt_log(path: &Path) -> io::Result<()> {
    let ts = Utc::now().timestamp();
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("session.jsonl");
    let quarantined = path.with_file_name(format!("{file_name}.corrupt-{ts}"));
    fs::rename(path, quarantined).await
}
