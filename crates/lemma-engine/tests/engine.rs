//! `Engine::open` failures, one per startup step.

mod common;

use std::error::Error;
use std::fs;

use common::DataDir;
use lemma_engine::{Engine, EngineOpenError};

fn open_error(result: Result<Engine, EngineOpenError>) -> EngineOpenError {
    match result {
        Ok(engine) => panic!("the engine opened: {engine:?}"),
        Err(e) => e,
    }
}

#[tokio::test]
async fn unreadable_secrets_json_fails_the_secrets_step() -> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
    fs::write(dir.0.join("secrets.json"), "not json")?;

    let error = open_error(Engine::open(&dir.0).await);

    assert!(
        matches!(error, EngineOpenError::SecretsJson(_)),
        "{error:?}"
    );
    assert!(error.to_string().contains("secrets.json"), "{error}");
    assert_eq!(
        fs::read_to_string(dir.0.join("secrets.json"))?,
        "not json",
        "the existing file is left as it was"
    );
    Ok(())
}

#[tokio::test]
async fn a_data_dir_that_is_a_file_fails_the_lock_step() -> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    fs::write(&dir.0, "")?;

    let error = open_error(Engine::open(&dir.0).await);
    fs::remove_file(&dir.0)?;

    assert!(
        matches!(&error, EngineOpenError::Lock { operation: "create", path, .. } if *path == dir.0),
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
async fn a_secrets_json_that_cannot_be_read_fails_the_secrets_step_and_is_kept()
-> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
    let unreadable = [0xff, 0xfe, 0x00];
    fs::write(dir.0.join("secrets.json"), unreadable)?;

    let error = open_error(Engine::open(&dir.0).await);

    assert!(matches!(error, EngineOpenError::Secrets(_)), "{error:?}");
    assert!(error.to_string().contains("secrets.json"), "{error}");
    assert_eq!(
        fs::read(dir.0.join("secrets.json"))?,
        unreadable,
        "the existing file is left as it was"
    );
    Ok(())
}

#[tokio::test]
async fn a_secrets_json_that_cannot_be_created_fails_the_secrets_step() -> Result<(), Box<dyn Error>>
{
    let dir = DataDir::new();
    fs::create_dir_all(dir.0.join("secrets.json.tmp"))?;

    let error = open_error(Engine::open(&dir.0).await);

    assert!(matches!(error, EngineOpenError::Secrets(_)), "{error:?}");
    assert!(error.to_string().contains("secrets.json"), "{error}");
    assert!(
        !dir.0.join("secrets.json").exists(),
        "no partial secrets.json is left"
    );
    Ok(())
}

#[tokio::test]
async fn the_first_open_creates_secrets_json_that_later_opens_reuse() -> Result<(), Box<dyn Error>>
{
    let dir = DataDir::new();
    Engine::open(&dir.0).await?.close().await;
    let created = fs::read(dir.0.join("secrets.json"))?;

    Engine::open(&dir.0).await?.close().await;

    assert_eq!(
        fs::read(dir.0.join("secrets.json"))?,
        created,
        "the second open keeps the secret"
    );
    assert!(
        !dir.0.join("secrets.json.tmp").exists(),
        "the staged file is renamed into place"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;

        let mode = fs::metadata(dir.0.join("secrets.json"))?
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600, "only the owner can read the secret");
    }
    Ok(())
}

#[tokio::test]
async fn an_unparsable_settings_file_stops_startup_by_name_and_is_kept()
-> Result<(), Box<dyn Error>> {
    for name in ["providers.json", "drafts.json"] {
        let dir = DataDir::new();
        fs::create_dir_all(&dir.0)?;
        let path = dir.0.join(name);
        fs::write(&path, "not json")?;

        let error = open_error(Engine::open(&dir.0).await);

        assert!(
            matches!(
                (name, &error),
                ("providers.json", EngineOpenError::Providers(_))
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
async fn built_in_providers_that_cannot_be_stored_fail_the_providers_step()
-> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    fs::create_dir_all(dir.0.join("providers.json.tmp"))?;

    let error = open_error(Engine::open(&dir.0).await);

    assert!(matches!(error, EngineOpenError::Providers(_)), "{error:?}");
    assert!(error.to_string().contains("providers.json"), "{error}");
    Ok(())
}

#[tokio::test]
async fn a_sessions_path_that_is_a_file_fails_the_sessions_step() -> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    fs::create_dir_all(&dir.0)?;
    fs::write(dir.0.join("sessions"), "not a directory")?;

    let error = open_error(Engine::open(&dir.0).await);

    assert!(matches!(error, EngineOpenError::Sessions(_)), "{error:?}");
    assert!(error.to_string().contains("open sessions"), "{error}");
    Ok(())
}

#[tokio::test]
async fn a_second_engine_on_the_same_data_dir_is_rejected_by_lemma_lock()
-> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    let first = Engine::open(&dir.0).await?;

    let second = open_error(Engine::open(&dir.0).await);
    assert!(
        matches!(second, EngineOpenError::DataDirLocked(_)),
        "expected DataDirLocked, got {second:?}"
    );

    first.close().await;
    Engine::open(&dir.0).await?.close().await;
    Ok(())
}

#[tokio::test]
async fn a_lock_file_that_cannot_be_opened_is_not_reported_as_held() -> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    let lock_path = dir.0.join("lemma.lock");
    fs::create_dir_all(&lock_path)?;

    let error = open_error(Engine::open(&dir.0).await);

    assert!(
        matches!(&error, EngineOpenError::Lock { operation: "open", path, .. } if *path == lock_path),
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
async fn shutdown_is_repeatable() -> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    let engine = Engine::open(&dir.0).await?;
    engine.shutdown();
    let cb = engine.shutdown_fn();
    cb();
    engine.close().await;
    Ok(())
}
