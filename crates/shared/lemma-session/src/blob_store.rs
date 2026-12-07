use std::io;
use std::path::PathBuf;

use tokio::fs;

use crate::session_error::SessionError;

/// Content-addressed binary blob store under `<data_dir>/blobs/<sha256>`.
#[derive(Debug, Clone)]
pub struct BlobStore {
    dir: PathBuf,
}

impl BlobStore {
    /// Creates a blob store rooted at `dir`.
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    /// Writes `bytes` under its lowercase SHA-256 hex digest when not already
    /// present and returns the 64-character hex digest.
    ///
    /// # Errors
    ///
    /// [`SessionError::Store`] when creating `blobs/` or writing the blob file
    /// fails.
    pub async fn put(&self, bytes: &[u8]) -> Result<String, SessionError> {
        use sha2::{Digest, Sha256};

        let hash = hex::encode(Sha256::digest(bytes));
        fs::create_dir_all(&self.dir).await?;
        let path = self.dir.join(&hash);
        if !fs::try_exists(&path).await? {
            fs::write(&path, bytes).await?;
        }
        Ok(hash)
    }

    /// Reads the blob identified by `hash`, returning `Ok(None)` when absent.
    ///
    /// # Errors
    ///
    /// [`SessionError::InvalidBlobHash`] when `hash` is not 64 lowercase ASCII
    /// hex digits, and [`SessionError::Store`] when reading the blob fails.
    pub async fn get(&self, hash: &str) -> Result<Option<Vec<u8>>, SessionError> {
        if !is_sha256_hex(hash) {
            return Err(SessionError::InvalidBlobHash(hash.to_owned()));
        }
        match fs::read(self.dir.join(hash)).await {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(SessionError::from(e)),
        }
    }
}

fn is_sha256_hex(hash: &str) -> bool {
    hash.len() == 64
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
