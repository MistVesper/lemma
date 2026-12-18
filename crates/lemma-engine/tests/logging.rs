//! The engine's log file under a temporary data directory.

use std::env;
use std::error::Error;
use std::fs;
use std::panic;
use std::path::Path;

use lemma_engine::Engine;
use lemma_engine::logging::{Console, install};
use uuid::Uuid;

#[tokio::test]
async fn opening_the_engine_writes_its_events_to_the_log_file() -> Result<(), Box<dyn Error>> {
    let dir = env::temp_dir().join(format!("lemma-engine-log-file-{}", Uuid::new_v4()));
    install(Console::Stderr);
    let engine = Engine::open(&dir).await?;
    let _ = panic::catch_unwind(|| panic!("log file event"));
    engine.close().await;

    let log = read_log(&dir.join("logs"))?;
    assert!(log.contains("log file event"), "events of the run: {log}");
    let _ = fs::remove_dir_all(&dir);
    Ok(())
}

fn read_log(logs: &Path) -> Result<String, Box<dyn Error>> {
    let mut names: Vec<String> = fs::read_dir(logs)?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("lemma.") && name.ends_with(".log"))
        .collect();
    names.sort();
    let [name] = names.as_slice() else {
        return Err(format!("expected one log file in {logs:?}, found {names:?}").into());
    };
    Ok(fs::read_to_string(logs.join(name))?)
}
