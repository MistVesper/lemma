use std::io;
use std::path::PathBuf;

use thiserror::Error;

/// Why a data directory cannot be locked.
#[derive(Debug, Error)]
pub enum DataDirLockError {
    /// Another engine instance already holds `<data_dir>/lemma.lock`.
    #[error("data directory is locked by another running instance: {0}")]
    Held(String),
    /// The data directory could not be created, or its `lemma.lock` could not be
    /// opened or locked for a reason other than another instance holding it.
    #[error("{operation} {}: {source}", .path.display())]
    Io {
        /// The operation that failed: `create`, `open`, or `lock`.
        operation: &'static str,
        /// The data directory or lock file the operation failed on.
        path: PathBuf,
        /// The file system error.
        source: io::Error,
    },
}
