//! Atomic JSON settings files against real file system faults.

use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::FutureExt;
use futures::future;
use lemma_store::json_file::{self, JsonFile};
use uuid::Uuid;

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

fn increment(value: &mut u32) -> io::Result<u32> {
    *value += 1;
    Ok(*value)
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

    json_file::write(&dir.file(), &7)?;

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

    let Err(error) = json_file::write(&dir.file(), &2) else {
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

    let Err(error) = json_file::write(&dir.file(), &2) else {
        return Err("the write succeeded".into());
    };

    assert_names(&error, &dir.file());
    assert_eq!(fs::read_to_string(dir.file().join("kept"))?, "kept");
    Ok(())
}

#[tokio::test]
async fn a_missing_file_opens_as_the_default_and_is_not_created() -> Result<(), Box<dyn Error>> {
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

#[tokio::test]
async fn an_update_is_visible_in_memory_and_after_reopening() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let settings = JsonFile::<u32>::open(dir.file())?;

    assert_eq!(settings.update(increment).await?, 1);

    assert_eq!(settings.read(|value| *value).await, 1);
    let reopened = JsonFile::<u32>::open(dir.file())?;
    assert_eq!(reopened.read(|value| *value).await, 1);
    Ok(())
}

#[tokio::test]
async fn a_rejected_change_writes_nothing() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let settings = JsonFile::<u32>::open(dir.file())?;

    let result: io::Result<()> = settings
        .update(|value| {
            *value = 9;
            Err(io::Error::other("rejected"))
        })
        .await;

    assert!(result.is_err(), "{result:?}");
    assert_eq!(settings.read(|value| *value).await, 0);
    assert!(!dir.file().exists(), "nothing is written");
    Ok(())
}

#[tokio::test]
async fn a_failed_write_keeps_memory_and_file_and_a_later_update_works()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let settings = JsonFile::<u32>::open(dir.file())?;
    settings.update(increment).await?;
    fs::create_dir(dir.staged())?;

    let Err(error) = settings.update(increment).await else {
        return Err("the update succeeded".into());
    };

    assert_names(&error, &dir.file());
    assert_eq!(settings.read(|value| *value).await, 1);
    assert_eq!(fs::read_to_string(dir.file())?, "1");

    fs::remove_dir(dir.staged())?;
    assert_eq!(settings.update(increment).await?, 2);
    assert_eq!(fs::read_to_string(dir.file())?, "2");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_updates_are_all_kept() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let settings = Arc::new(JsonFile::<u32>::open(dir.file())?);

    let updates = (0..16).map(|_| {
        let settings = Arc::clone(&settings);
        tokio::spawn(async move { settings.update(increment).await })
    });
    for update in future::join_all(updates).await {
        update??;
    }

    assert_eq!(settings.read(|value| *value).await, 16);
    assert_eq!(fs::read_to_string(dir.file())?, "16");
    Ok(())
}

#[tokio::test]
async fn a_dropped_update_leaves_memory_and_file_in_agreement() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let settings = JsonFile::<u32>::open(dir.file())?;
    settings.update(increment).await?;

    let polled_once = settings.update(increment).now_or_never();
    assert!(polled_once.is_none(), "the write is still running");

    let in_memory = settings.read(|value| *value).await;
    assert_eq!(fs::read_to_string(dir.file())?, in_memory.to_string());
    assert_eq!(settings.update(increment).await?, in_memory + 1);
    Ok(())
}
