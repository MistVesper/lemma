use std::error::Error;
use std::fs;
use std::io;
use std::sync::Arc;

use futures::future;

use super::{JsonFile, TempDir, assert_names};

fn increment(value: &mut u32) -> io::Result<u32> {
    *value += 1;
    Ok(*value)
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
    use futures::FutureExt;

    let dir = TempDir::new()?;
    let settings = JsonFile::<u32>::open(dir.file())?;
    settings.update(increment).await?;

    let polled_once = settings.update(increment).now_or_never();
    assert!(polled_once.is_none(), "the write is still running");

    assert_eq!(settings.read(|value| *value).await, 2, "memory");
    assert_eq!(fs::read_to_string(dir.file())?, "2", "file");
    Ok(())
}
