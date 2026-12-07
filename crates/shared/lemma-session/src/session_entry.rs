use std::collections::HashMap;
use std::io;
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
    use tokio::io::AsyncWriteExt;

    let mut line = serde_json::to_string(entry)?;
    line.push('\n');
    let mut file = fs::OpenOptions::new().append(true).open(path).await?;
    file.write_all(line.as_bytes()).await?;
    file.flush().await?;
    Ok(())
}

pub(crate) async fn read_messages(path: &Path) -> Result<Vec<Message>, SessionError> {
    match fs::read_to_string(path).await {
        Ok(raw) => Ok(parse_session_log(&raw)?.messages),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(SessionError::from(e)),
    }
}

pub(crate) fn parse_session_log(raw: &str) -> Result<ParsedSessionLog, SessionError> {
    let mut lines = raw.lines();
    let Some(first) = lines.next() else {
        return Err(SessionError::Store("empty session log".to_owned()));
    };
    let SessionEntry::Header {
        version: 1,
        id,
        directory,
        created_at,
    } = serde_json::from_str::<SessionEntry>(first)?
    else {
        return Err(SessionError::Store("invalid session log header".to_owned()));
    };

    let mut title = String::new();
    let mut updated_at = created_at;
    let mut messages: Vec<Message> = Vec::new();
    let mut index_by_id: HashMap<Uuid, usize> = HashMap::new();

    for line in lines {
        match serde_json::from_str::<SessionEntry>(line)? {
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
