use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use lemma_exec::adapter::{HttpConnector, ReqwestTransport};
use lemma_store::provider::{ProviderError, ProviderService};
use lemma_store::session::SessionService;
use tokio::time;

use crate::agent::Agent;
use crate::data_dir_lock::DataDirLock;
use crate::engine_open_error::EngineOpenError;
use crate::logging;
use crate::rpc;

type HostConnector = HttpConnector<ReqwestTransport>;

const SHUTDOWN_WAIT: Duration = Duration::from_secs(3);

/// Handle to the engine over one exclusively locked data directory (`lemma.lock`,
/// `providers.json`, `drafts.json`, `sessions/*.jsonl`, and `workspaces/`). Clones share
/// one engine.
#[derive(Debug, Clone)]
pub struct Engine {
    inner: Arc<EngineInner>,
}

#[derive(Debug)]
struct EngineInner {
    agent: Arc<Agent<HostConnector>>,
    router: Router,
    data_dir_lock: DataDirLock,
}

impl Engine {
    /// Opens the engine over `data_dir`: acquires an exclusive non-blocking OS lock
    /// on `<data_dir>/lemma.lock`, attaches the log file under `<data_dir>/logs`,
    /// opens `providers.json` and seeds missing built-in providers, opens `drafts.json`,
    /// and lists the sessions of `sessions/*.jsonl`.
    ///
    /// # Errors
    ///
    /// [`EngineOpenError`] naming the startup step that failed.
    pub async fn open(data_dir: &Path) -> Result<Self, EngineOpenError> {
        let data_dir_lock = DataDirLock::acquire(data_dir)?;
        logging::attach_file(data_dir);
        let transport = ReqwestTransport::new();
        let providers = open_providers(data_dir, HttpConnector::new(transport.clone()))
            .await
            .map(Arc::new)
            .map_err(EngineOpenError::Providers)?;
        let sessions = SessionService::open(data_dir)
            .await
            .map_err(EngineOpenError::Sessions)?;
        let agent = Arc::new(Agent::new(
            sessions,
            Arc::clone(&providers),
            Some(transport),
        ));
        let router = rpc::build_router(providers, &agent);
        Ok(Self {
            inner: Arc::new(EngineInner {
                agent,
                router,
                data_dir_lock,
            }),
        })
    }

    /// The Connect router serving the engine's services.
    pub fn router(&self) -> Router {
        self.inner.router.clone()
    }

    /// Aborts active runs and closes all open server-streaming watchers immediately.
    pub fn shutdown(&self) {
        self.inner.agent.shutdown();
    }

    /// Returns a `'static` callback that invokes [`Self::shutdown`].
    pub fn shutdown_fn(&self) -> impl Fn() + Send + Sync + use<> {
        let engine = self.clone();
        move || engine.shutdown()
    }

    /// Signals shutdown, waits up to 3 seconds for active runs to settle, and releases
    /// `lemma.lock` even while other clones remain. Closing again is harmless.
    pub async fn close(&self) {
        self.shutdown();
        let settled = time::timeout(SHUTDOWN_WAIT, self.inner.agent.wait_all_idle()).await;
        report_unsettled_runs(settled.is_err());
        self.inner.data_dir_lock.release();
    }
}

async fn open_providers(
    data_dir: &Path,
    connector: HostConnector,
) -> Result<ProviderService<HostConnector>, ProviderError> {
    let providers = ProviderService::open(data_dir, connector)?;
    providers.seed_defaults().await?;
    Ok(providers)
}

fn report_unsettled_runs(timed_out: bool) {
    if timed_out {
        tracing::warn!("active runs did not settle within {SHUTDOWN_WAIT:?}; closing anyway");
    }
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
