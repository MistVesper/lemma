use std::fs::{self, File, TryLockError};
use std::io;
use std::path::Path;
use std::sync::{Mutex, PoisonError};

use crate::engine_open_error::EngineOpenError;

/// The exclusive OS lock on `<data_dir>/lemma.lock`, held until it is released or dropped.
#[derive(Debug)]
pub(crate) struct DataDirLock(Mutex<Option<File>>);

impl DataDirLock {
    /// Creates `data_dir` when it is missing and locks it without waiting for another holder.
    ///
    /// # Errors
    ///
    /// [`EngineOpenError::DataDirLocked`] when another engine holds the lock, or
    /// [`EngineOpenError::Lock`] naming the file system operation that failed.
    pub(crate) fn acquire(data_dir: &Path) -> Result<Self, EngineOpenError> {
        fs::create_dir_all(data_dir).map_err(|e| lock_error("create", data_dir, e))?;
        let lock_path = data_dir.join("lemma.lock");
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)
            .map_err(|e| lock_error("open", &lock_path, e))?;
        file.try_lock().map_err(|e| try_lock_error(&lock_path, e))?;
        Ok(Self(Mutex::new(Some(file))))
    }

    /// Lets another engine open the data directory; does nothing once released.
    pub(crate) fn release(&self) {
        let file = self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
        drop(file);
    }
}

fn try_lock_error(lock_path: &Path, error: TryLockError) -> EngineOpenError {
    match error {
        TryLockError::WouldBlock => EngineOpenError::DataDirLocked(lock_path.display().to_string()),
        TryLockError::Error(source) => lock_error("lock", lock_path, source),
    }
}

fn lock_error(operation: &'static str, path: &Path, source: io::Error) -> EngineOpenError {
    EngineOpenError::Lock {
        operation,
        path: path.to_owned(),
        source,
    }
}

#[cfg(test)]
mod tests {
    use std::fs::TryLockError;
    use std::io;
    use std::path::Path;

    use super::{EngineOpenError, try_lock_error};

    #[test]
    fn a_failed_lock_call_is_reported_apart_from_a_held_lock() {
        let path = Path::new("data/lemma.lock");
        let unsupported = io::Error::from(io::ErrorKind::Unsupported);

        let held = try_lock_error(path, TryLockError::WouldBlock);
        let failed = try_lock_error(path, TryLockError::Error(unsupported));

        assert!(
            matches!(held, EngineOpenError::DataDirLocked(_)),
            "{held:?}"
        );
        assert!(
            matches!(
                &failed,
                EngineOpenError::Lock { operation: "lock", source, .. }
                    if source.kind() == io::ErrorKind::Unsupported
            ),
            "{failed:?}"
        );
        assert!(
            failed
                .to_string()
                .starts_with(&format!("lock {}: ", path.display())),
            "{failed}"
        );
    }
}
