use std::io;

use lemma_core::FieldRule;
use thiserror::Error;

/// Errors surfaced by the workspaces and the directories sessions work in.
#[derive(Debug, Error)]
pub enum WorkspaceError {
    /// The directory is not an absolute path to an existing directory.
    #[error("directory not found: {0}")]
    DirectoryNotFound(String),
    /// The directory is the data directory or a path inside it outside `workspaces/<name>`.
    #[error("protected directory inside the data directory: {0}")]
    DataDirForbidden(String),
    /// The name of a new workspace broke this rule.
    #[error("invalid workspace name: {0:?}")]
    InvalidName(FieldRule),
    /// Target workspace is absent.
    #[error("workspace not found")]
    NotFound,
    /// A session is bound to the workspace or a directory inside it.
    #[error("workspace in use")]
    InUse,
    /// Reading or writing the data directory failed.
    #[error("workspace store: {0}")]
    Store(String),
}

impl From<io::Error> for WorkspaceError {
    fn from(e: io::Error) -> Self {
        Self::Store(e.to_string())
    }
}
