use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use chrono::Utc;
use tokio::fs;
use uuid::Uuid;

use crate::session::item::Session;
use crate::session::session_entry;
use crate::session::session_error::SessionError;

/// Reads the session of every `<id>.jsonl` in `sessions_dir`, repairing or renaming
/// aside logs that are not intact.
pub(super) async fn scan(sessions_dir: &Path) -> Result<HashMap<Uuid, Session>, SessionError> {
    let mut sessions = HashMap::new();
    let mut read_dir = match fs::read_dir(sessions_dir).await {
        Ok(dir) => dir,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(sessions),
        Err(e) => return Err(SessionError::from(e)),
    };
    while let Some(entry) = read_dir.next_entry().await? {
        let path = entry.path();
        let Some(id) = log_file_id(&path) else {
            continue;
        };
        match scan_log(&path, id).await {
            Ok(session) => sessions.extend(session.map(|session| (id, session))),
            Err(err) => {
                tracing::warn!(path = %path.display(), error = %err, "skipped session log");
            }
        }
    }
    Ok(sessions)
}

fn log_file_id(path: &Path) -> Option<Uuid> {
    if path.extension().and_then(|ext| ext.to_str()) != Some("jsonl") {
        return None;
    }
    path.file_stem()
        .and_then(|stem| stem.to_str())
        .and_then(|stem| Uuid::parse_str(stem).ok())
}

async fn scan_log(path: &Path, expected_id: Uuid) -> Result<Option<Session>, SessionError> {
    if !fs::metadata(path).await?.is_file() {
        return Ok(None);
    }
    let raw = fs::read(path).await?;
    let complete = session_entry::complete_len(&raw);
    if complete == 0 {
        fs::remove_file(path).await?;
        return Ok(None);
    }
    if complete < raw.len()
        && let Err(err) = truncate_log(path, complete).await
    {
        tracing::warn!(path = %path.display(), error = %err, "torn session log not truncated");
    }
    let reason = match session_entry::parse_session_log(&raw[..complete]) {
        Ok(parsed) if parsed.session.id == expected_id => return Ok(Some(parsed.session)),
        Ok(parsed) => format!("header id {} differs from the file name", parsed.session.id),
        Err(err) => err.to_string(),
    };
    let quarantined = quarantine_corrupt_log(path, expected_id).await?;
    tracing::error!(quarantined = %quarantined.display(), %reason, "session log quarantined");
    Ok(None)
}

async fn truncate_log(path: &Path, len: usize) -> io::Result<()> {
    let file = fs::OpenOptions::new().write(true).open(path).await?;
    file.set_len(len as u64).await?;
    file.sync_data().await
}

async fn quarantine_corrupt_log(path: &Path, id: Uuid) -> io::Result<PathBuf> {
    let quarantined = path.with_file_name(format!("{id}.jsonl.corrupt-{}", Utc::now().timestamp()));
    fs::rename(path, &quarantined).await?;
    Ok(quarantined)
}
