use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};

use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::sync::Mutex;
use tokio::task;

/// A value of type `T` held in memory and persisted as one JSON file that is replaced
/// atomically; clones share the value, which changes only after its file does.
#[derive(Debug, Clone)]
pub struct JsonFile<T> {
    path: PathBuf,
    /// Held during an update, from reading the value to replacing it.
    updating: Arc<Mutex<()>>,
    value: Arc<RwLock<T>>,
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
            updating: Arc::default(),
            value: Arc::new(RwLock::new(value)),
        })
    }

    /// Returns what `view` extracts from the current value, after any update in
    /// progress.
    pub async fn read<R>(&self, view: impl FnOnce(&T) -> R) -> R {
        let _settled = self.updating.lock().await;
        self.peek(view)
    }

    /// Returns what `view` extracts from the current value, which is the one before
    /// the update in progress, if any.
    pub fn peek<R>(&self, view: impl FnOnce(&T) -> R) -> R {
        view(&self.value.read().unwrap_or_else(PoisonError::into_inner))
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
        T: Send + Sync + 'static,
    {
        let updating = Arc::clone(&self.updating).lock_owned().await;
        let mut next = self.peek(T::clone);
        let output = change(&mut next)?;
        let path = self.path.clone();
        let value = Arc::clone(&self.value);
        task::spawn_blocking(move || {
            let _updating = updating;
            write_json(&path, &next)?;
            *value.write().unwrap_or_else(PoisonError::into_inner) = next;
            Ok::<_, io::Error>(())
        })
        .await
        .map_err(io::Error::from)??;
        Ok(output)
    }
}

/// Atomically replaces `path` with `value` as JSON, through a synced
/// `<path>.tmp` that only the owner can access on Unix. The directory of `path`
/// must exist. Blocks the thread until the content is on disk. Every write of one
/// `path` uses the same `<path>.tmp`, so the caller must serialize concurrent
/// writes to that `path`.
///
/// # Errors
///
/// [`io::Error`] naming `path`; an existing file keeps its content.
pub fn write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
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

#[cfg(test)]
mod tests {
    mod update;

    use std::env;
    use std::error::Error;
    use std::fs;
    use std::io;
    use std::path::{Path, PathBuf};

    use uuid::Uuid;

    use super::{JsonFile, write_json};

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> io::Result<Self> {
            let dir = env::temp_dir().join(format!("lemma-json-file-{}", Uuid::new_v4()));
            fs::create_dir_all(&dir)?;
            Ok(Self(dir))
        }

        fn file(&self) -> PathBuf {
            self.0.join("settings.json")
        }

        /// Occupying this path with a directory makes every write fail.
        fn staged(&self) -> PathBuf {
            self.0.join("settings.json.tmp")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn assert_names(error: &io::Error, path: &Path) {
        assert!(
            error.to_string().contains(&path.display().to_string()),
            "{error}"
        );
    }

    #[test]
    fn write_replaces_the_file_and_leaves_no_staged_file() -> Result<(), Box<dyn Error>> {
        let dir = TempDir::new()?;
        fs::write(dir.file(), "a longer previous content")?;

        write_json(&dir.file(), &7)?;

        assert_eq!(fs::read_to_string(dir.file())?, "7");
        assert!(!dir.staged().exists(), "the staged file is renamed");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            let mode = fs::metadata(dir.file())?.permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "only the owner can access the file");
        }
        Ok(())
    }

    #[test]
    fn a_write_that_cannot_stage_keeps_the_file() -> Result<(), Box<dyn Error>> {
        let dir = TempDir::new()?;
        fs::write(dir.file(), "1")?;
        fs::create_dir(dir.staged())?;

        let Err(error) = write_json(&dir.file(), &2) else {
            return Err("the write succeeded".into());
        };

        assert_names(&error, &dir.file());
        assert_eq!(fs::read_to_string(dir.file())?, "1");
        Ok(())
    }

    #[test]
    fn a_write_that_cannot_rename_keeps_the_target() -> Result<(), Box<dyn Error>> {
        let dir = TempDir::new()?;
        fs::create_dir(dir.file())?;
        fs::write(dir.file().join("kept"), "kept")?;

        let Err(error) = write_json(&dir.file(), &2) else {
            return Err("the write succeeded".into());
        };

        assert_names(&error, &dir.file());
        assert_eq!(fs::read_to_string(dir.file().join("kept"))?, "kept");
        Ok(())
    }

    #[tokio::test]
    async fn a_missing_file_opens_as_the_default_and_is_not_created() -> Result<(), Box<dyn Error>>
    {
        let dir = TempDir::new()?;

        let settings = JsonFile::<u32>::open(dir.file())?;

        assert_eq!(settings.read(|value| *value).await, 0);
        assert!(!dir.file().exists(), "open does not create the file");
        Ok(())
    }

    #[test]
    fn an_unparsable_file_fails_to_open_and_is_kept() -> Result<(), Box<dyn Error>> {
        let dir = TempDir::new()?;
        fs::write(dir.file(), "not json")?;

        let Err(error) = JsonFile::<u32>::open(dir.file()) else {
            return Err("the file opened".into());
        };

        assert_names(&error, &dir.file());
        assert_eq!(fs::read_to_string(dir.file())?, "not json");
        Ok(())
    }

    #[test]
    fn an_unreadable_file_fails_to_open() -> Result<(), Box<dyn Error>> {
        let dir = TempDir::new()?;
        fs::create_dir(dir.file())?;

        let Err(error) = JsonFile::<u32>::open(dir.file()) else {
            return Err("a directory opened".into());
        };

        assert_names(&error, &dir.file());
        assert!(dir.file().is_dir(), "the target is left as it was");
        Ok(())
    }
}
