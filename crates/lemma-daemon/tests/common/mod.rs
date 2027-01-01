use std::env;
use std::error::Error;
use std::fs;
use std::path::PathBuf;

use lemma_engine::{CatalogRefresh, Engine};
use uuid::Uuid;

pub(crate) struct DataDir(PathBuf);

impl Drop for DataDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// An engine over a temporary data directory that outlives it.
pub(crate) async fn open_engine() -> Result<(DataDir, Engine), Box<dyn Error>> {
    let dir = DataDir(env::temp_dir().join(format!("lemma-daemon-test-{}", Uuid::new_v4())));
    let engine = Engine::open(&dir.0, CatalogRefresh::Disabled).await?;
    Ok((dir, engine))
}
