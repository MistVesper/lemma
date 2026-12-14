use std::fs::{self, File, TryLockError};
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use lemma_exec::adapter::{HttpConnector, ReqwestTransport};
use lemma_store::db::{self, DbOpenError, DbPool};
use tokio::time;

use crate::agent::Agent;
use crate::engine_open_error::EngineOpenError;
use crate::rpc;
use crate::secrets::Secrets;

type HostAgent = Agent<HttpConnector<ReqwestTransport>, ReqwestTransport>;

/// Connect services over one exclusively locked data directory (`lemma.lock`,
/// `secrets.json`, `lemma.db`, `sessions/*.jsonl`, and `workspaces/`).
#[derive(Debug)]
pub struct Engine {
    router: Router,
    db: DbPool,
    agent: Arc<HostAgent>,
    _lock_file: File,
}

impl Engine {
    /// Opens the engine over `data_dir`: acquires an exclusive non-blocking OS lock
    /// on `<data_dir>/lemma.lock`, loads or stages `secrets.json`, opens and migrates
    /// `lemma.db`, seeds built-in providers once, and incrementally syncs `session_index`
    /// from `sessions/*.jsonl`.
    ///
    /// # Errors
    ///
    /// [`EngineOpenError`] naming the startup step that failed.
    pub async fn open(data_dir: &Path) -> Result<Self, EngineOpenError> {
        let lock_file = acquire_data_dir_lock(data_dir)?;
        let secrets = load_or_create_secrets(data_dir)?;
        let db = db::open(&data_dir.join("lemma.db"))
            .await
            .map_err(|e| match e {
                DbOpenError::Migration(migrate) => EngineOpenError::Migration(migrate.to_string()),
                DbOpenError::Database(other) => EngineOpenError::Database(other.to_string()),
            })?;
        let built = rpc::build_router(db.clone(), &secrets.secret_key, data_dir).await?;
        Ok(Self {
            router: built.router,
            db,
            agent: built.agent,
            _lock_file: lock_file,
        })
    }

    /// The Connect router serving the engine's services.
    pub fn router(&self) -> Router {
        self.router.clone()
    }

    /// Aborts active runs and closes all open server-streaming watchers immediately.
    pub fn shutdown(&self) {
        self.agent.shutdown();
    }

    /// Returns a `'static` callback that invokes [`Self::shutdown`].
    pub fn shutdown_fn(&self) -> impl Fn() + Send + Sync + 'static {
        let agent = Arc::clone(&self.agent);
        move || agent.shutdown()
    }

    /// Signals shutdown, waits for active runs to settle, closes the database pool, and releases `lemma.lock`.
    pub async fn close(self) {
        self.agent.shutdown();
        let _ = time::timeout(Duration::from_secs(3), self.agent.wait_all_idle()).await;
        self.db.close().await;
    }

    pub(crate) fn shutdown_handle(&self) -> Arc<HostAgent> {
        Arc::clone(&self.agent)
    }
}

fn acquire_data_dir_lock(data_dir: &Path) -> Result<File, EngineOpenError> {
    fs::create_dir_all(data_dir)
        .map_err(|e| EngineOpenError::Secrets(format!("create {}: {e}", data_dir.display())))?;
    let lock_path = data_dir.join("lemma.lock");
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|e| EngineOpenError::Secrets(format!("open {}: {e}", lock_path.display())))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(EngineOpenError::DataDirLocked(
            lock_path.display().to_string(),
        )),
        Err(TryLockError::Error(e)) => Err(EngineOpenError::Secrets(format!(
            "lock {}: {e}",
            lock_path.display()
        ))),
    }
}

fn load_or_create_secrets(data_dir: &Path) -> Result<Secrets, EngineOpenError> {
    let path = data_dir.join("secrets.json");
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str(&raw).map_err(EngineOpenError::SecretsJson),
        Err(e) if e.kind() == io::ErrorKind::NotFound => create_secrets(data_dir, &path)
            .map_err(|e| EngineOpenError::Secrets(format!("create {}: {e}", path.display()))),
        Err(e) => Err(EngineOpenError::Secrets(format!(
            "read {}: {e}",
            path.display()
        ))),
    }
}

fn create_secrets(data_dir: &Path, path: &Path) -> io::Result<Secrets> {
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;

    use rand::RngExt;

    let secrets = Secrets {
        secret_key: hex::encode(rand::rng().random::<[u8; 32]>()),
    };
    fs::create_dir_all(data_dir)?;
    let staged = path.with_extension("json.tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&staged)?;
    serde_json::to_writer(&mut file, &secrets)?;
    file.sync_all()?;
    fs::rename(&staged, path)?;
    Ok(secrets)
}
