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
    /// Canonical paths of the bound directories, sorted and without duplicates.
    pub directories: Vec<String>,
    /// Last modification timestamp.
    pub updated_at: DateTime<Utc>,
}
