use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use uuid::Uuid;

use crate::model::{ApiFormat, Message as CoreMessage};

#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Session {
    pub id: Uuid,
    pub title: String,
    pub leaf_id: Option<Uuid>,
    #[sqlx(json(nullable))]
    pub last_model: Option<LastModel>,
    /// Canonical path of the workspace directory the session is bound to.
    pub directory: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LastModel {
    pub provider_id: Uuid,
    pub model: String,
}

#[derive(Debug, Clone, PartialEq, sqlx::FromRow)]
pub struct Message {
    pub id: Uuid,
    pub session_id: Uuid,
    pub parent_id: Option<Uuid>,
    #[sqlx(json)]
    pub body: CoreMessage,
    pub status: MessageStatus,
    pub error: Option<String>,
    pub provider_id: Option<Uuid>,
    pub model: Option<String>,
    pub api_format: Option<ApiFormat>,
    pub label: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Message {
    pub fn role(&self) -> &'static str {
        match self.body {
            CoreMessage::User { .. } => "user",
            CoreMessage::Assistant { .. } => "assistant",
            CoreMessage::ToolResult { .. } => "tool",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[sqlx(rename_all = "lowercase")]
pub enum MessageStatus {
    Streaming,
    Done,
    Aborted,
    Error,
}

/// The settled state of a streaming placeholder.
#[derive(Debug, Clone)]
pub struct MessageUpdate {
    pub body: CoreMessage,
    pub status: MessageStatus,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionTree {
    pub leaf_id: Option<Uuid>,
    /// Oldest first.
    pub messages: Vec<Message>,
}

/// The parent of a new turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BranchTarget {
    ActiveLeaf,
    Root,
    Message(Uuid),
}

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("title required")]
    TitleRequired,
    #[error("session not found")]
    NotFound,
    #[error("message not found")]
    MessageNotFound,
    #[error("invalid branch point")]
    InvalidBranchPoint,
    #[error("directory not found: {0}")]
    DirectoryNotFound(String),
    /// A parent link points at an absent message.
    #[error("not found: {0}")]
    Missing(String),
    #[error("db: {0}")]
    Store(String),
}

impl From<sqlx::Error> for SessionError {
    fn from(e: sqlx::Error) -> Self {
        Self::Store(e.to_string())
    }
}
