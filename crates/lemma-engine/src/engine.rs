use std::fs::{self, File, TryLockError};
use std::io;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use lemma_exec::adapter::{HttpConnector, ReqwestTransport};
use lemma_store::json_file;
use tokio::time;

use crate::agent::Agent;
use crate::engine_open_error::EngineOpenError;
use crate::logging;
use crate::rpc;
use crate::secrets::Secrets;

type HostAgent = Agent<HttpConnector<ReqwestTransport>, ReqwestTransport>;

const SHUTDOWN_WAIT: Duration = Duration::from_secs(3);

/// Connect services over one exclusively locked data directory (`lemma.lock`,
/// `secrets.json`, `providers.json`, `drafts.json`, `sessions/*.jsonl`, and `workspaces/`).
#[derive(Debug)]
pub struct Engine {
    router: Router,
    agent: Arc<HostAgent>,
    _lock_file: File,
}

impl Engine {
    /// Opens the engine over `data_dir`: acquires an exclusive non-blocking OS lock
    /// on `<data_dir>/lemma.lock`, attaches the log file under `<data_dir>/logs`,
    /// loads or creates `secrets.json`, opens `providers.json` and seeds missing built-in
    /// providers, opens `drafts.json`, and lists the sessions of `sessions/*.jsonl`.
    ///
    /// # Errors
    ///
    /// [`EngineOpenError`] naming the startup step that failed.
    pub async fn open(data_dir: &Path) -> Result<Self, EngineOpenError> {
        let lock_file = acquire_data_dir_lock(data_dir)?;
        logging::attach_file(data_dir);
        let secrets = load_or_create_secrets(data_dir)?;
        let built = rpc::build_router(&secrets.secret_key, data_dir).await?;
        Ok(Self {
            router: built.router,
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

    /// Signals shutdown, waits for active runs to settle, and releases `lemma.lock`.
    pub async fn close(self) {
        self.agent.shutdown();
        let settled = time::timeout(SHUTDOWN_WAIT, self.agent.wait_all_idle()).await;
        report_unsettled_runs(settled.is_err());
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
    fs::create_dir_all(data_dir).map_err(|e| lock_error("create", data_dir, e))?;
    let lock_path = data_dir.join("lemma.lock");
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .map_err(|e| lock_error("open", &lock_path, e))?;
    file.try_lock().map_err(|e| try_lock_error(&lock_path, e))?;
    Ok(file)
}

fn try_lock_error(lock_path: &Path, error: TryLockError) -> EngineOpenError {
    match error {
        TryLockError::WouldBlock => EngineOpenError::DataDirLocked(lock_path.display().to_string()),
        TryLockError::Error(source) => lock_error("lock", lock_path, source),
    }
}

fn lock_error(operation: &'static str, path: &Path, source: io::Error) -> EngineOpenError {
    EngineOpenError::Lock {
        operation,
        path: path.to_owned(),
        source,
    }
}

fn load_or_create_secrets(data_dir: &Path) -> Result<Secrets, EngineOpenError> {
    let path = data_dir.join("secrets.json");
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str(&raw).map_err(EngineOpenError::SecretsJson),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            create_secrets(&path).map_err(|e| EngineOpenError::Secrets(e.to_string()))
        }
        Err(e) => Err(EngineOpenError::Secrets(format!(
            "read {}: {e}",
            path.display()
        ))),
    }
}

fn create_secrets(path: &Path) -> io::Result<Secrets> {
    use rand::RngExt;

    let secrets = Secrets {
        secret_key: hex::encode(rand::rng().random::<[u8; 32]>()),
    };
    json_file::write(path, &secrets)?;
    Ok(secrets)
}

#[cfg(test)]
mod tests {
    use std::fmt::{Debug, Write};
    use std::fs::TryLockError;
    use std::io;
    use std::path::Path;
    use std::sync::{Arc, Mutex, PoisonError};

    use tracing::field::{Field, Visit};
    use tracing::subscriber::set_default;
    use tracing::{Event, Subscriber};
    use tracing_subscriber::layer::{Context, SubscriberExt};

    use super::{EngineOpenError, report_unsettled_runs, try_lock_error};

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

    #[test]
    fn a_failed_lock_call_is_reported_apart_from_a_held_lock() {
        let path = Path::new("data/lemma.lock");
        let unsupported = io::Error::from(io::ErrorKind::Unsupported);

        let held = try_lock_error(path, TryLockError::WouldBlock);
        let failed = try_lock_error(path, TryLockError::Error(unsupported));

        assert!(
            matches!(held, EngineOpenError::DataDirLocked(_)),
            "{held:?}"
        );
        assert!(
            matches!(
                &failed,
                EngineOpenError::Lock { operation: "lock", source, .. }
                    if source.kind() == io::ErrorKind::Unsupported
            ),
            "{failed:?}"
        );
        assert!(
            failed
                .to_string()
                .starts_with(&format!("lock {}: ", path.display())),
            "{failed}"
        );
    }
}
