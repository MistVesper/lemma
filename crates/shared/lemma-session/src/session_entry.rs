use std::collections::HashMap;
use std::io::{self, SeekFrom};
use std::path::Path;

use chrono::{DateTime, Utc};
use lemma_model::ApiFormat;
use serde::{Deserialize, Serialize};
use tokio::fs;
use uuid::Uuid;

use crate::message::{Message, MessageBody, MessageStatus};
use crate::session_error::SessionError;

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum SessionEntry {
    Header {
        version: u32,
        id: Uuid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        directory: Option<String>,
        created_at: DateTime<Utc>,
    },
    SessionInfo {
        title: String,
        updated_at: DateTime<Utc>,
    },
    Message {
        id: Uuid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent_id: Option<Uuid>,
        body: Box<MessageBody>,
        status: MessageStatus,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        error: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        provider_id: Option<Uuid>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        api_format: Option<String>,
        created_at: DateTime<Utc>,
    },
    Label {
        target_id: Uuid,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        created_at: DateTime<Utc>,
    },
}

#[derive(Debug)]
pub(crate) struct ParsedSessionLog {
    pub(crate) id: Uuid,
    pub(crate) directory: Option<String>,
    pub(crate) title: String,
    pub(crate) created_at: DateTime<Utc>,
    pub(crate) updated_at: DateTime<Utc>,
    pub(crate) messages: Vec<Message>,
}

pub(crate) async fn write_new_log(
    sessions_dir: &Path,
    path: &Path,
    header: &SessionEntry,
) -> Result<(), SessionError> {
    fs::create_dir_all(sessions_dir).await?;
    let mut line = serde_json::to_string(header)?;
    line.push('\n');
    fs::write(path, line).await?;
    Ok(())
}

pub(crate) async fn append_entry(path: &Path, entry: &SessionEntry) -> Result<(), SessionError> {
    use tokio::io::{AsyncSeekExt, AsyncWriteExt};

    let mut line = serde_json::to_vec(entry)?;
    line.push(b'\n');
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .await?;
    discard_incomplete_line(&mut file).await?;
    file.seek(SeekFrom::End(0)).await?;
    file.write_all(&line).await?;
    file.flush().await?;
    Ok(())
}

pub(crate) async fn read_messages(path: &Path) -> Result<Vec<Message>, SessionError> {
    match fs::read(path).await {
        Ok(raw) => Ok(parse_session_log(&raw)?.messages),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(SessionError::from(e)),
    }
}

pub(crate) fn complete_len(raw: &[u8]) -> usize {
    raw.iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |newline| newline + 1)
}

pub(crate) fn parse_session_log(raw: &[u8]) -> Result<ParsedSessionLog, SessionError> {
    let complete = &raw[..complete_len(raw)];
    let mut lines = complete
        .strip_suffix(b"\n")
        .unwrap_or(complete)
        .split(|&byte| byte == b'\n');
    let Some(first) = lines.next().filter(|line| !line.is_empty()) else {
        return Err(SessionError::Store("empty session log".to_owned()));
    };
    let SessionEntry::Header {
        version: 1,
        id,
        directory,
        created_at,
    } = serde_json::from_slice::<SessionEntry>(first)?
    else {
        return Err(SessionError::Store("invalid session log header".to_owned()));
    };

    let mut title = String::new();
    let mut updated_at = created_at;
    let mut messages: Vec<Message> = Vec::new();
    let mut index_by_id: HashMap<Uuid, usize> = HashMap::new();

    for line in lines {
        match serde_json::from_slice::<SessionEntry>(line)? {
            SessionEntry::Header { .. } => {
                return Err(SessionError::Store(
                    "duplicate session log header".to_owned(),
                ));
            }
            SessionEntry::SessionInfo {
                title: next_title,
                updated_at: at,
            } => {
                title = next_title;
                updated_at = at;
            }
            SessionEntry::Message {
                id: message_id,
                parent_id,
                body,
                status,
                error,
                provider_id,
                model,
                api_format,
                created_at: at,
            } => {
                let api_format = match api_format.as_deref() {
                    Some(raw_fmt) => {
                        let Some(parsed) = ApiFormat::parse(raw_fmt) else {
                            return Err(SessionError::Store(format!(
                                "unknown api format: {raw_fmt}"
                            )));
                        };
                        Some(parsed)
                    }
                    None => None,
                };
                updated_at = at;
                index_by_id.insert(message_id, messages.len());
                messages.push(Message {
                    id: message_id,
                    session_id: id,
                    parent_id,
                    body: *body,
                    status,
                    error,
                    provider_id,
                    model,
                    api_format,
                    label: None,
                    created_at: at,
                });
            }
            SessionEntry::Label {
                target_id,
                label,
                created_at: at,
            } => {
                updated_at = at;
                if let Some(&idx) = index_by_id.get(&target_id) {
                    messages[idx].label = label;
                }
            }
        }
    }

    Ok(ParsedSessionLog {
        id,
        directory,
        title,
        created_at,
        updated_at,
        messages,
    })
}

async fn discard_incomplete_line(file: &mut fs::File) -> io::Result<()> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};

    let empty = file.metadata().await?.len() == 0;
    if empty || ends_with_newline(file).await? {
        return Ok(());
    }
    let mut raw = Vec::new();
    file.rewind().await?;
    file.read_to_end(&mut raw).await?;
    file.set_len(complete_len(&raw) as u64).await
}

async fn ends_with_newline(file: &mut fs::File) -> io::Result<bool> {
    use tokio::io::{AsyncReadExt, AsyncSeekExt};

    file.seek(SeekFrom::End(-1)).await?;
    Ok(file.read_u8().await? == b'\n')
}
