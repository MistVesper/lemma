use std::io;

use thiserror::Error;

/// Why the content of a host directory cannot be listed.
#[derive(Debug, Error)]
pub enum HostDirectoryError {
    /// The directory is the forbidden directory or inside it.
    #[error("directory inside the forbidden directory")]
    Forbidden,
    /// The directory is missing, is not a directory, cannot be read, or has a path that is not
    /// Unicode.
    #[error(transparent)]
    Io(#[from] io::Error),
}
