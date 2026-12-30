use std::collections::HashMap;

use chrono::{DateTime, Utc};
use lemma_core::{ApiFormat, Failure, Message as CoreMessage};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::message::{ContextUpdate, Message, MessageStatus};
use crate::session::Session;
use crate::session_error::SessionError;

/// One append-only JSONL record stored in `<data_dir>/sessions/<session_id>.jsonl`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEntry {
    /// First line of a session log declaring its immutable identity and first bound directories.
    Header {
        /// Schema version (`1`).
        version: u32,
        /// Session UUID.
        id: Uuid,
        /// Canonical bound directories, sorted and without duplicates.
        directories: Vec<String>,
        /// Creation timestamp.
        created_at: DateTime<Utc>,
    },
    /// Session rename record. Like a label, it leaves the `updated_at` of the session alone.
    SessionInfo {
        /// Updated session title.
        title: String,
        /// Update timestamp.
        updated_at: DateTime<Utc>,
    },
    /// Replacement of the bound directories.
    Directories {
        /// Canonical bound directories, sorted and without duplicates.
        directories: Vec<String>,
        /// Update timestamp.
        updated_at: DateTime<Utc>,
    },
    /// Settled message node appended to the tree.
    Message {
        /// Message UUID.
        id: Uuid,
        /// Parent message UUID; `None` for root messages.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent_id: Option<Uuid>,
        /// Canonical message content.
        body: Box<CoreMessage>,
        /// Context values that changed at this user message.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        context_update: Option<ContextUpdate>,
        /// Settled status.
        status: MessageStatus,
        /// Failure that ended the message, set when `status == Error`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        failure: Option<Failure>,
        /// Endpoint ID for assistant messages.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        endpoint_id: Option<String>,
        /// Model ID for assistant messages.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// API format wire string for assistant messages.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        api_format: Option<String>,
        /// Creation timestamp.
        created_at: DateTime<Utc>,
    },
    /// Branch label mutation on an existing message node.
    Label {
        /// Target message UUID.
        target_id: Uuid,
        /// New label (`None` clears).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        /// Mutation timestamp.
        created_at: DateTime<Utc>,
    },
    /// Explicit active-branch cursor switch (`SetSessionLeaf`).
    Leaf {
        /// Selected active leaf UUID (`None` rewinds before root).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        leaf_id: Option<Uuid>,
        /// Mutation timestamp.
        updated_at: DateTime<Utc>,
    },
}

/// Complete session state reconstructed by replaying a `.jsonl` log.
#[derive(Debug)]
pub(crate) struct ParsedSessionLog {
    /// Metadata of the header, latest rename, bound directories, and active leaf, updated at the
    /// latest message, leaf, or directories record.
    pub(crate) session: Session,
    /// All settled messages in append order with labels projected.
    pub(crate) messages: Vec<Message>,
}

impl From<&Message> for SessionEntry {
    fn from(message: &Message) -> Self {
        Self::Message {
            id: message.id,
            parent_id: message.parent_id,
            body: Box::new(message.body.clone()),
            context_update: message.context_update.clone(),
            status: message.status,
            failure: message.failure.clone(),
            endpoint_id: message.endpoint_id.clone(),
            model: message.model.clone(),
            api_format: message.api_format.map(|format| format.as_str().to_owned()),
            created_at: message.created_at,
        }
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
        mut directories,
        created_at,
    } = serde_json::from_slice::<SessionEntry>(first)?
    else {
        return Err(SessionError::Store("invalid session log header".to_owned()));
    };

    let mut title = String::new();
    let mut leaf_id = None;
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
                title: next_title, ..
            } => title = next_title,
            SessionEntry::Directories {
                directories: next_directories,
                updated_at: at,
            } => {
                directories = next_directories;
                updated_at = at;
            }
            SessionEntry::Message {
                id: message_id,
                parent_id,
                body,
                context_update,
                status,
                failure,
                endpoint_id,
                model,
                api_format,
                created_at: at,
            } => {
                if status == MessageStatus::Error && failure.is_none() {
                    return Err(SessionError::Store(
                        "error message missing failure".to_owned(),
                    ));
                }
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
                leaf_id = Some(message_id);
                index_by_id.insert(message_id, messages.len());
                messages.push(Message {
                    id: message_id,
                    parent_id,
                    body: *body,
                    context_update,
                    status,
                    failure,
                    endpoint_id,
                    model,
                    api_format,
                    label: None,
                    created_at: at,
                });
            }
            SessionEntry::Label {
                target_id, label, ..
            } => {
                let Some(&idx) = index_by_id.get(&target_id) else {
                    return Err(SessionError::Store(format!(
                        "label for unknown message {target_id}"
                    )));
                };
                messages[idx].label = label;
            }
            SessionEntry::Leaf {
                leaf_id: next_leaf,
                updated_at: at,
            } => {
                if let Some(target) = next_leaf
                    && !index_by_id.contains_key(&target)
                {
                    return Err(SessionError::Store(format!(
                        "leaf at unknown message {target}"
                    )));
                }
                updated_at = at;
                leaf_id = next_leaf;
            }
        }
    }

    Ok(ParsedSessionLog {
        session: Session {
            id,
            title,
            leaf_id,
            directories,
            updated_at,
        },
        messages,
    })
}
