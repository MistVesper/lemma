use std::io::{self, SeekFrom};
use std::path::{Path, PathBuf};

use tokio::fs;

use crate::session::item::Session;
use crate::session::message::Message;
use crate::session::session_entry::{self, SessionEntry};
use crate::session::session_error::SessionError;

/// Appends records to one session log and knows the length of its last good record.
#[derive(Debug)]
pub struct SessionLogWriter {
    path: PathBuf,
    len: u64,
}

impl SessionLogWriter {
    /// Reads the `.jsonl` log at `path` without modifying it, returning the session it
    /// describes and its settled messages in append order.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when reading or parsing fails.
    pub async fn load(path: PathBuf) -> Result<(Session, Vec<Message>, Self), SessionError> {
        let raw = fs::read(&path).await?;
        let parsed = session_entry::parse_session_log(&raw)?;
        let len = session_entry::complete_len(&raw) as u64;
        Ok((parsed.session, parsed.messages, Self { path, len }))
    }

    /// Appends `entries` as one batch, one JSONL record per line in a single write
    /// followed by a single sync. The log is cut to its last good record before the
    /// write, and again when the write fails, so no record of a failed batch stays in it.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when the log is shorter than its last saved record, or
    /// when serialization, opening, cutting, writing, or syncing fails.
    pub async fn append(&mut self, entries: &[SessionEntry]) -> Result<(), SessionError> {
        use tokio::io::AsyncSeekExt;

        let mut lines = Vec::new();
        for entry in entries {
            serde_json::to_writer(&mut lines, entry)?;
            lines.push(b'\n');
        }
        let mut file = fs::OpenOptions::new().write(true).open(&self.path).await?;
        if file.metadata().await?.len() < self.len {
            return Err(SessionError::Store(
                "session log is shorter than its last saved record".to_owned(),
            ));
        }
        file.set_len(self.len).await?;
        file.seek(SeekFrom::Start(self.len)).await?;
        let written = write_synced(&mut file, &lines).await;
        self.len += written.as_ref().map_or(0, |()| lines.len() as u64);
        let _ = file.set_len(self.len).await;
        Ok(written?)
    }
}

pub(crate) async fn write_new_log(
    sessions_dir: &Path,
    path: &Path,
    header: &SessionEntry,
) -> Result<(), SessionError> {
    fs::create_dir_all(sessions_dir).await?;
    let mut line = serde_json::to_vec(header)?;
    line.push(b'\n');
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .await?;
    Ok(write_synced(&mut file, &line).await?)
}

async fn write_synced(file: &mut fs::File, bytes: &[u8]) -> io::Result<()> {
    use tokio::io::AsyncWriteExt;

    file.write_all(bytes).await?;
    file.flush().await?;
    file.sync_data().await
}
