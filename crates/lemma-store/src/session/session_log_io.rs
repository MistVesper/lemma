use std::fs::Metadata;
use std::io::{self, SeekFrom};
use std::path::Path;
use std::time::UNIX_EPOCH;

use tokio::fs;

use crate::session::message::Message;
use crate::session::session_entry::{ParsedSessionLog, SessionEntry, parse_session_log};
use crate::session::session_error::SessionError;

const TAIL_SCAN_CHUNK: u64 = 8_192;

pub(crate) fn file_stamp(meta: &Metadata) -> (i64, i64) {
    let size = i64::try_from(meta.len()).unwrap_or(i64::MAX);
    let mtime_ns = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_nanos()).ok())
        .unwrap_or(0);
    (size, mtime_ns)
}

pub(crate) async fn write_new_log(
    sessions_dir: &Path,
    path: &Path,
    header: &SessionEntry,
) -> Result<(i64, i64), SessionError> {
    use tokio::io::AsyncWriteExt;

    fs::create_dir_all(sessions_dir).await?;
    let mut line = serde_json::to_vec(header)?;
    line.push(b'\n');
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(path)
        .await?;
    file.write_all(&line).await?;
    file.flush().await?;
    Ok(file_stamp(&file.metadata().await?))
}

/// Opens an existing `.jsonl` log for appending, physically truncating any torn trailing bytes.
///
/// # Errors
///
/// [`SessionError::Store`] when opening, truncating, or seeking fails.
pub async fn open_append_log(path: &Path) -> Result<fs::File, SessionError> {
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .await?;
    let valid_len = truncate_incomplete_tail(&mut file).await?;
    if valid_len == 0 {
        return Err(SessionError::Store("empty session log".to_owned()));
    }
    Ok(file)
}

/// Appends one JSONL entry to an already aligned log file and returns its new `(file_size, mtime_ns)`.
///
/// # Errors
///
/// [`SessionError::Store`] when serialization, write, flush, or stat fails.
pub async fn append_entry_to_file(
    file: &mut fs::File,
    entry: &SessionEntry,
) -> Result<(i64, i64), SessionError> {
    use tokio::io::{AsyncSeekExt, AsyncWriteExt};

    let mut line = serde_json::to_vec(entry)?;
    line.push(b'\n');
    file.seek(SeekFrom::End(0)).await?;
    file.write_all(&line).await?;
    file.flush().await?;
    Ok(file_stamp(&file.metadata().await?))
}

pub(crate) async fn append_entry(
    path: &Path,
    entry: &SessionEntry,
) -> Result<(i64, i64), SessionError> {
    let mut file = open_append_log(path).await?;
    append_entry_to_file(&mut file, entry).await
}

/// Reads and parses a `.jsonl` log from disk without modifying it.
///
/// # Errors
///
/// [`SessionError::Store`] when reading or parsing fails.
pub async fn read_parsed_log(path: &Path) -> Result<ParsedSessionLog, SessionError> {
    let raw = fs::read(path).await?;
    parse_session_log(&raw)
}

pub(crate) async fn read_messages(path: &Path) -> Result<Vec<Message>, SessionError> {
    match fs::read(path).await {
        Ok(raw) => Ok(parse_session_log(&raw)?.messages),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(SessionError::from(e)),
    }
}

pub(crate) async fn truncate_incomplete_tail(file: &mut fs::File) -> io::Result<u64> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

    let len = file.metadata().await?.len();
    if len == 0 {
        return Ok(0);
    }
    file.seek(SeekFrom::End(-1)).await?;
    if file.read_u8().await? == b'\n' {
        file.seek(SeekFrom::End(0)).await?;
        return Ok(len);
    }

    let mut cursor = len;
    let mut buf = vec![0_u8; TAIL_SCAN_CHUNK as usize];
    while cursor > 0 {
        let chunk_len = cursor.min(TAIL_SCAN_CHUNK);
        cursor -= chunk_len;
        file.seek(SeekFrom::Start(cursor)).await?;
        let slice = &mut buf[..chunk_len as usize];
        file.read_exact(slice).await?;
        if let Some(pos) = slice.iter().rposition(|&b| b == b'\n') {
            let valid_len = cursor + pos as u64 + 1;
            file.set_len(valid_len).await?;
            file.flush().await?;
            file.seek(SeekFrom::End(0)).await?;
            return Ok(valid_len);
        }
    }
    Ok(0)
}
