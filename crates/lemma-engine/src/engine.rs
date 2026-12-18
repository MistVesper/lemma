use std::fs::{self, File};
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
use crate::logging;
use crate::rpc;
use crate::secrets::Secrets;

type HostAgent = Agent<HttpConnector<ReqwestTransport>, ReqwestTransport>;

const SHUTDOWN_WAIT: Duration = Duration::from_secs(3);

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
    /// on `<data_dir>/lemma.lock`, attaches the log file under `<data_dir>/logs`,
    /// loads or stages `secrets.json`, opens and migrates `lemma.db`, seeds built-in
    /// providers once, and incrementally syncs `session_index` from `sessions/*.jsonl`.
    ///
    /// # Errors
    ///
    /// [`EngineOpenError`] naming the startup step that failed.
    pub async fn open(data_dir: &Path) -> Result<Self, EngineOpenError> {
        let lock_file = acquire_data_dir_lock(data_dir)?;
        logging::attach_file(data_dir);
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
        let settled = time::timeout(SHUTDOWN_WAIT, self.agent.wait_all_idle()).await;
        report_unsettled_runs(settled.is_err());
        self.db.close().await;
    }

    pub(crate) fn shutdown_handle(&self) -> Arc<HostAgent> {
        Arc::clone(&self.agent)
    }
}

fn report_unsettled_runs(timed_out: bool) {
    if timed_out {
        tracing::warn!("active runs did not settle within {SHUTDOWN_WAIT:?}; closing anyway");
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
    file.try_lock()
        .map_err(|_| EngineOpenError::DataDirLocked(lock_path.display().to_string()))?;
    Ok(file)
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

#[cfg(test)]
mod tests {
    use std::fmt::{Debug, Write};
    use std::sync::{Arc, Mutex, PoisonError};

    use tracing::field::{Field, Visit};
    use tracing::subscriber::set_default;
    use tracing::{Event, Subscriber};
    use tracing_subscriber::layer::{Context, SubscriberExt};

    use super::report_unsettled_runs;

    #[derive(Debug, Clone)]
    struct CapturedEvents(Arc<Mutex<Vec<String>>>);

    impl<S: Subscriber> tracing_subscriber::Layer<S> for CapturedEvents {
        fn on_event(&self, event: &Event<'_>, _ctx: Context<'_, S>) {
            let mut message = String::new();
            event.record(&mut MessageVisitor(&mut message));
            let level = event.metadata().level();
            self.0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(format!("{level} {message}"));
        }
    }

    struct MessageVisitor<'msg>(&'msg mut String);

    impl Visit for MessageVisitor<'_> {
        fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
            let _ = write!(self.0, "{}={value:?} ", field.name());
        }
    }

    #[test]
    fn a_wait_that_timed_out_is_reported_as_unsettled_runs() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let subscriber = tracing_subscriber::registry().with(CapturedEvents(Arc::clone(&events)));
        let _guard = set_default(subscriber);

        report_unsettled_runs(true);

        let events = events.lock().unwrap_or_else(PoisonError::into_inner);
        assert!(
            events
                .iter()
                .any(|event| event.starts_with("WARN") && event.contains("did not settle")),
            "{events:?}"
        );
    }
}
