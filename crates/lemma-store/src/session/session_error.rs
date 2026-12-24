use std::io;

use thiserror::Error;

/// Errors surfaced by the session domain.
#[derive(Debug, Error)]
pub enum SessionError {
    /// The title was empty after trimming.
    #[error("title required")]
    TitleRequired,
    /// Target session is absent.
    #[error("session not found")]
    NotFound,
    /// Target message is absent.
    #[error("message not found")]
    MessageNotFound,
    /// Target message cannot serve as a branch or leaf boundary.
    #[error("invalid branch point")]
    InvalidBranchPoint,
    /// The directory is not an absolute path to an existing directory.
    #[error("directory not found: {0}")]
    DirectoryNotFound(String),
    /// The directory is the data directory or inside it.
    #[error("directory inside the data directory: {0}")]
    DataDirForbidden(String),
    /// Target session or message node is absent from the message tree.
    #[error("not found: {0}")]
    Missing(String),
    /// Reading or writing the session logs, workspaces, or drafts failed.
    #[error("session store: {0}")]
    Store(String),
}

impl From<io::Error> for SessionError {
    fn from(e: io::Error) -> Self {
        Self::Store(e.to_string())
    }
}

impl From<serde_json::Error> for SessionError {
    fn from(e: serde_json::Error) -> Self {
        Self::Store(e.to_string())
    }
}
