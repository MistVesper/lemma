//! JSON settings files, replaced atomically on disk. A [`JsonFile`] keeps an
//! in-memory copy that changes only after its file does.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::sync::Mutex;
use tokio::task;

/// A value of type `T` held in memory and persisted as one JSON file; clones share
/// the value.
#[derive(Debug, Clone)]
pub struct JsonFile<T> {
    path: PathBuf,
    value: Arc<Mutex<T>>,
}

impl<T: Clone + Default + Serialize + DeserializeOwned> JsonFile<T> {
    /// Loads `path`, or starts from `T::default()` without creating the file
    /// when it is missing.
    ///
    /// # Errors
    ///
    /// [`io::Error`] naming `path` when the file cannot be read or parsed; the
    /// file is left as it was.
    pub fn open(path: PathBuf) -> io::Result<Self> {
        let value = match fs::read(&path) {
            Ok(json) => {
                serde_json::from_slice(&json).map_err(|e| with_path("parse", &path, &e.into()))?
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => T::default(),
            Err(e) => return Err(with_path("read", &path, &e)),
        };
        Ok(Self {
            path,
            value: Arc::new(Mutex::new(value)),
        })
    }

    /// Returns what `view` extracts from the current value, after any update in
    /// progress.
    pub async fn read<R>(&self, view: impl FnOnce(&T) -> R) -> R {
        view(&*self.value.lock().await)
    }

    /// Applies `change` to a copy of the value, writes the copy, then makes it
    /// current. Updates run one at a time. A write that has started completes
    /// even when the returned future is dropped.
    ///
    /// # Errors
    ///
    /// The error of `change`, or an [`io::Error`] naming the file when it cannot
    /// be written. The value is unchanged in both cases.
    pub async fn update<R, E: From<io::Error>>(
        &self,
        change: impl FnOnce(&mut T) -> Result<R, E>,
    ) -> Result<R, E>
    where
        T: Send + 'static,
    {
        let mut value = Arc::clone(&self.value).lock_owned().await;
        let mut next = T::clone(&value);
        let output = change(&mut next)?;
        let path = self.path.clone();
        task::spawn_blocking(move || {
            write(&path, &next)?;
            *value = next;
            Ok::<_, io::Error>(())
        })
        .await
        .map_err(io::Error::from)??;
        Ok(output)
    }
}

/// Atomically replaces `path` with `value` as JSON, through a synced
/// `<path>.tmp` that only the owner can access on Unix.
///
/// # Errors
///
/// [`io::Error`] naming `path`; an existing file keeps its content.
pub fn write<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    replace(path, value).map_err(|e| with_path("write", path, &e))
}

fn replace<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    use std::io::Write;
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;

    let json = serde_json::to_vec(value)?;
    let staged = path.with_added_extension("tmp");
    let mut options = File::options();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&staged)?;
    file.write_all(&json)?;
    file.sync_all()?;
    fs::rename(&staged, path)
}

fn with_path(action: &str, path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(
        error.kind(),
        format!("{action} {}: {error}", path.display()),
    )
}
