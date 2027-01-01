//! Opening an engine, with one failure per startup step, and closing it.

mod common;

use std::error::Error;
use std::fs;

use common::DataDir;
use lemma_core::wire::{Reply, Request};
use lemma_engine::{CatalogRefresh, Engine, EngineOpenError};
use lemma_fs::DataDirLockError;

fn open_error(result: Result<Engine, EngineOpenError>) -> EngineOpenError {
    match result {
        Ok(engine) => panic!("the engine opened: {engine:?}"),
        Err(e) => e,
    }
}

#[tokio::test]
async fn a_data_dir_that_is_a_file_fails_the_lock_step() -> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    fs::write(&dir.0, "")?;

    let error = open_error(Engine::open(&dir.0, CatalogRefresh::Disabled).await);
    fs::remove_file(&dir.0)?;

    assert!(
        matches!(&error, EngineOpenError::DataDirLock(DataDirLockError::Io { operation: "create", path, .. }) if *path == dir.0),
        "{error:?}"
    );
    assert!(
        error
            .to_string()
            .starts_with(&format!("create {}: ", dir.0.display())),
        "{error}"
    );
    Ok(())
}

#[tokio::test]
async fn an_unparsable_settings_file_stops_startup_by_name_and_is_kept()
-> Result<(), Box<dyn Error>> {
    for name in ["providers.json", "environment.json", "drafts.json"] {
        let dir = DataDir::new();
        fs::create_dir_all(&dir.0)?;
        let path = dir.0.join(name);
        fs::write(&path, "not json")?;

        let error = open_error(Engine::open(&dir.0, CatalogRefresh::Disabled).await);

        assert!(
            matches!(
                (name, &error),
                ("providers.json", EngineOpenError::Providers(_))
                    | ("environment.json", EngineOpenError::Environment(_))
                    | ("drafts.json", EngineOpenError::Sessions(_))
            ),
            "{name}: {error:?}"
        );
        assert!(
            error.to_string().contains(&path.display().to_string()),
            "{error}"
        );
        assert_eq!(fs::read_to_string(&path)?, "not json", "{name} is kept");
    }
    Ok(())
}

#[tokio::test]
async fn a_new_data_dir_lists_built_in_providers_without_storing_them() -> Result<(), Box<dyn Error>>
{
    let dir = DataDir::new();

    let engine = Engine::open(&dir.0, CatalogRefresh::Disabled).await?;
    let models = engine.call(Request::ListProviders).await;
    let web = engine.call(Request::ListWebProviders).await;
    engine.close().await;

    assert!(
        matches!(&models, Ok(Reply::ListProviders(listed))
            if !listed.providers.is_empty() && listed.providers.iter().all(|p| p.builtin)),
        "{models:?}"
    );
    assert!(
        matches!(&web, Ok(Reply::ListWebProviders(listed)) if listed.len() == 3),
        "{web:?}"
    );
    for name in ["providers.json", "auth.db"] {
        assert!(!dir.0.join(name).exists(), "{name} is not created");
    }
    Ok(())
}

#[tokio::test]
async fn a_sessions_path_that_is_a_file_fails_the_sessions_step() -> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
    fs::write(dir.0.join("sessions"), "not a directory")?;

    let error = open_error(Engine::open(&dir.0, CatalogRefresh::Disabled).await);

    assert!(matches!(error, EngineOpenError::Sessions(_)), "{error:?}");
    assert!(error.to_string().contains("open sessions"), "{error}");
    Ok(())
}

#[tokio::test]
async fn a_second_engine_on_the_same_data_dir_is_rejected_by_lemma_lock()
-> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    let first = Engine::open(&dir.0, CatalogRefresh::Disabled).await?;

    let second = open_error(Engine::open(&dir.0, CatalogRefresh::Disabled).await);
    assert!(
        matches!(
            second,
            EngineOpenError::DataDirLock(DataDirLockError::Held(_))
        ),
        "expected a held lock, got {second:?}"
    );

    first.close().await;
    Engine::open(&dir.0, CatalogRefresh::Disabled)
        .await?
        .close()
        .await;
    Ok(())
}

#[tokio::test]
async fn a_lock_file_that_cannot_be_opened_is_not_reported_as_held() -> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    let lock_path = dir.0.join("lemma.lock");
    fs::create_dir_all(&lock_path)?;

    let error = open_error(Engine::open(&dir.0, CatalogRefresh::Disabled).await);

    assert!(
        matches!(&error, EngineOpenError::DataDirLock(DataDirLockError::Io { operation: "open", path, .. }) if *path == lock_path),
        "{error:?}"
    );
    assert!(
        error
            .to_string()
            .starts_with(&format!("open {}: ", lock_path.display())),
        "{error}"
    );
    Ok(())
}

#[tokio::test]
async fn closing_frees_the_data_dir_while_clones_of_the_engine_remain() -> Result<(), Box<dyn Error>>
{
    let dir = DataDir::new();
    let engine = Engine::open(&dir.0, CatalogRefresh::Disabled).await?;
    let clone = engine.clone();

    engine.close().await;
    let reopened = Engine::open(&dir.0, CatalogRefresh::Disabled).await?;
    clone.close().await;

    let third = open_error(Engine::open(&dir.0, CatalogRefresh::Disabled).await);
    assert!(
        matches!(
            third,
            EngineOpenError::DataDirLock(DataDirLockError::Held(_))
        ),
        "closing the first engine again keeps the lock of the second: {third:?}"
    );
    reopened.close().await;
    Ok(())
}

#[tokio::test]
async fn shutdown_is_repeatable() -> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    let engine = Engine::open(&dir.0, CatalogRefresh::Disabled).await?;
    engine.shutdown();
    let cb = engine.shutdown_fn();
    cb();
    engine.close().await;
    Ok(())
}
