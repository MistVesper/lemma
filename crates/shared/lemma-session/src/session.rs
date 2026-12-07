use chrono::{DateTime, Utc};
use uuid::Uuid;

/// One session's persisted metadata.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// Session id.
    pub id: Uuid,
    /// Display title; empty until named.
    pub title: String,
    /// Active leaf message id in the tree.
    pub leaf_id: Option<Uuid>,
    /// Canonical workspace directory path, when bound.
    pub directory: Option<String>,
    /// Creation timestamp.
    pub created_at: DateTime<Utc>,
    /// Last modification timestamp.
    pub updated_at: DateTime<Utc>,
}
