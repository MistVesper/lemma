use std::fmt::{self, Debug};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use lemma_core::wire::{Reply, Request, ShellOption, WatchRequest};
use lemma_core::{Failure, FailureReason};
use lemma_exec::adapter::{HttpConnector, ReqwestTransport};
use lemma_exec::tool::{CancelToken, HostShell};
use lemma_store::environment::EnvironmentService;
use lemma_store::provider::{ProviderError, ProviderService};
use lemma_store::session::SessionService;
use tokio::sync::{OwnedRwLockReadGuard, RwLock};
use tokio::{task, time};

use crate::agent::{Agent, ConnectionId};
use crate::data_dir_lock::DataDirLock;
use crate::engine_open_error::EngineOpenError;
use crate::logging;
use crate::request::{self, RequestHandler};
use crate::watch::Watch;

type HostConnector = HttpConnector<ReqwestTransport>;

const SHUTDOWN_WAIT: Duration = Duration::from_secs(3);

/// Handle to the engine over one exclusively locked data directory (`lemma.lock`,
/// `providers.json`, `environment.json`, `drafts.json`, `sessions/*.jsonl`, `workspaces/`,
/// and `scratch/`). Clones share one engine.
#[derive(Clone)]
pub struct Engine {
    inner: Arc<EngineInner>,
}

struct EngineInner {
    handler: RequestHandler<HostConnector>,
    agent: Arc<Agent<HostConnector>>,
    /// Read by every local call while it runs, and written only by [`Engine::close`].
    local_calls: Arc<RwLock<()>>,
    data_dir_lock: DataDirLock,
}

impl Engine {
    /// Opens the engine over `data_dir`: acquires an exclusive non-blocking OS lock
    /// on `<data_dir>/lemma.lock`, attaches the log file under `<data_dir>/logs`,
    /// opens `providers.json` and seeds missing built-in providers, opens `environment.json`
    /// and `drafts.json`, and lists the sessions of `sessions/*.jsonl`.
    ///
    /// # Errors
    ///
    /// [`EngineOpenError`] naming the startup step that failed.
    pub async fn open(data_dir: &Path) -> Result<Self, EngineOpenError> {
        let data_dir_lock = DataDirLock::acquire(data_dir)?;
        logging::attach_file(data_dir);
        let transport = ReqwestTransport::new().map_err(EngineOpenError::HttpClient)?;
        let providers = open_providers(data_dir, HttpConnector::new(transport.clone()))
            .await
            .map(Arc::new)
            .map_err(EngineOpenError::Providers)?;
        let environment = EnvironmentService::open(data_dir, available_shells())
            .map(Arc::new)
            .map_err(EngineOpenError::Environment)?;
        let sessions = SessionService::open(data_dir)
            .await
            .map_err(EngineOpenError::Sessions)?;
        let agent = Arc::new(Agent::new(
            sessions,
            Arc::clone(&providers),
            Arc::clone(&environment),
            transport,
        ));
        let handler = RequestHandler::new(
            providers,
            environment,
            Arc::clone(&agent),
            ConnectionId::ENGINE,
        );
        Ok(Self {
            inner: Arc::new(EngineInner {
                handler,
                agent,
                local_calls: Arc::default(),
                data_dir_lock,
            }),
        })
    }

    /// Answers `request` with the [`Reply`] variant of the same name.
    ///
    /// A call that only touches local files finishes once started, even when the returned
    /// future is dropped. A call that reaches the network ([`Request::FetchModels`],
    /// [`Request::NewModels`], and [`Request::CheckProvider`]) stops with the future or with
    /// the engine. Direct calls share one connection, apart from every
    /// [`ClientConnection`](crate::ClientConnection), and control sessions as that one.
    ///
    /// # Errors
    ///
    /// The [`Failure`] clients show, or [`FailureReason::Internal`] once shutdown has begun.
    pub fn call(
        &self,
        request: Request,
    ) -> impl Future<Output = Result<Reply, Failure>> + Send + use<> {
        self.call_as(ConnectionId::ENGINE, request)
    }

    /// Answers `request` of `caller` like [`Self::call`]. Who controls the session it names is
    /// settled before this returns, so the requests of a connection count in the order sent.
    pub(crate) fn call_as(
        &self,
        caller: ConnectionId,
        request: Request,
    ) -> impl Future<Output = Result<Reply, Failure>> + Send + use<> {
        let inner = Arc::clone(&self.inner);
        let handler = inner.handler.of(caller);
        let admitted = handler.admit(&request);
        async move {
            if reaches_network(&request) {
                inner.call_until_shutdown(handler, request).await
            } else {
                inner.call_to_completion(handler, admitted, request).await
            }
        }
    }

    /// Starts a watch that delivers the [`WatchFrame`](lemma_core::wire::WatchFrame) variant of
    /// the same name.
    ///
    /// # Errors
    ///
    /// The [`Failure`] clients show, or [`FailureReason::Internal`] once shutdown has begun.
    pub fn watch(&self, request: WatchRequest) -> Result<Watch, Failure> {
        self.watch_as(ConnectionId::ENGINE, request)
    }

    /// Starts a watch of `caller` like [`Self::watch`].
    pub(crate) fn watch_as(
        &self,
        caller: ConnectionId,
        request: WatchRequest,
    ) -> Result<Watch, Failure> {
        if self.inner.agent.shutdown_token().is_cancelled() {
            return Err(shut_down());
        }
        self.inner.handler.of(caller).watch(request)
    }

    pub(crate) fn connect(&self) -> ConnectionId {
        self.inner.agent.table().connect()
    }

    /// Frees every session `connection` controls.
    pub(crate) fn disconnect(&self, connection: ConnectionId) {
        self.inner.agent.table().disconnect(connection);
    }

    /// Aborts active runs, ends every watch and network call, and rejects later calls.
    pub fn shutdown(&self) {
        self.inner.agent.shutdown();
    }

    /// Returns a `'static` callback that invokes [`Self::shutdown`].
    pub fn shutdown_fn(&self) -> impl Fn() + Send + Sync + use<> {
        let engine = self.clone();
        move || engine.shutdown()
    }

    /// Cancelled once shutdown has begun.
    pub(crate) fn shutdown_token(&self) -> CancelToken {
        self.inner.agent.shutdown_token().clone()
    }

    /// Signals shutdown, waits up to 3 seconds for local calls and active runs to finish, and
    /// releases `lemma.lock` even while other clones remain. Closing again is harmless.
    pub async fn close(&self) {
        self.shutdown();
        let drained = time::timeout(SHUTDOWN_WAIT, self.inner.drain()).await;
        if drained.is_err() {
            tracing::warn!("calls or runs did not finish within {SHUTDOWN_WAIT:?}; closing anyway");
        }
        self.inner.data_dir_lock.release();
    }
}

impl Debug for Engine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Engine").finish_non_exhaustive()
    }
}

impl EngineInner {
    async fn call_until_shutdown(
        &self,
        handler: RequestHandler<HostConnector>,
        request: Request,
    ) -> Result<Reply, Failure> {
        tokio::select! {
            biased;
            () = self.agent.shutdown_token().cancelled() => Err(shut_down()),
            answer = handler.call(request) => answer,
        }
    }

    async fn call_to_completion(
        &self,
        handler: RequestHandler<HostConnector>,
        admitted: Result<(), Failure>,
        request: Request,
    ) -> Result<Reply, Failure> {
        let running = self.admit_local_call().ok_or_else(shut_down)?;
        admitted?;
        task::spawn(async move {
            let _running = running;
            handler.call(request).await
        })
        .await
        .unwrap_or_else(|panicked| Err(request::internal(panicked.to_string())))
    }

    /// A guard [`Self::drain`] waits for, or `None` once shutdown has begun. Shutdown is
    /// checked while holding the guard, so that no call starts behind a finished drain.
    fn admit_local_call(&self) -> Option<OwnedRwLockReadGuard<()>> {
        let running = Arc::clone(&self.local_calls).try_read_owned().ok()?;
        (!self.agent.shutdown_token().is_cancelled()).then_some(running)
    }

    /// Waits for local calls before runs, because a call may still start one.
    async fn drain(&self) {
        let _idle = self.local_calls.write().await;
        self.agent.wait_all_idle().await;
    }
}

fn available_shells() -> Vec<ShellOption> {
    HostShell::installed()
        .iter()
        .map(|shell| ShellOption {
            id: shell.id().to_owned(),
            label: shell.label().to_owned(),
        })
        .collect()
}

async fn open_providers(
    data_dir: &Path,
    connector: HostConnector,
) -> Result<ProviderService<HostConnector>, ProviderError> {
    let providers = ProviderService::open(data_dir, connector)?;
    providers.seed_defaults().await?;
    Ok(providers)
}

fn reaches_network(request: &Request) -> bool {
    matches!(
        request,
        Request::FetchModels(_) | Request::NewModels(_) | Request::CheckProvider(_)
    )
}

fn shut_down() -> Failure {
    Failure::new(
        FailureReason::Internal,
        "the engine has shut down".to_owned(),
    )
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fmt::{Debug, Write};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::{env, fs};

    use tokio::time::Instant;
    use tracing::field::{Field, Visit};
    use tracing::subscriber::set_default;
    use tracing::{Event, Subscriber};
    use tracing_subscriber::layer::{Context, SubscriberExt};
    use uuid::Uuid;

    use super::{Engine, SHUTDOWN_WAIT};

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

    #[tokio::test(start_paused = true)]
    async fn a_call_that_never_finishes_delays_closing_by_three_seconds()
    -> Result<(), Box<dyn Error>> {
        let events = Arc::new(Mutex::new(Vec::new()));
        let subscriber = tracing_subscriber::registry().with(CapturedEvents(Arc::clone(&events)));
        let _guard = set_default(subscriber);
        let dir = env::temp_dir().join(format!("lemma-stuck-call-{}", Uuid::new_v4()));
        let engine = Engine::open(&dir).await?;
        let stuck = engine.inner.admit_local_call();
        assert!(stuck.is_some(), "an open engine admits calls");

        let started = Instant::now();
        engine.close().await;

        assert_eq!(started.elapsed(), SHUTDOWN_WAIT);
        let reopened = Engine::open(&dir).await?;
        reopened.close().await;
        let _ = fs::remove_dir_all(&dir);
        let events = events.lock().unwrap_or_else(PoisonError::into_inner);
        let warnings: Vec<_> = events
            .iter()
            .filter(|event| event.starts_with("WARN") && event.contains("did not finish"))
            .collect();
        assert_eq!(warnings.len(), 1, "only the stuck close warns: {events:?}");
        Ok(())
    }
}
