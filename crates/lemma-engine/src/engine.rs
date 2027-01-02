use std::fmt::{self, Debug};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use lemma_ai::LlmClient;
use lemma_core::wire::{
    Reply, Request, SessionFrame, SessionListFrame, WatchRequest, WatchSessionRequest,
};
use lemma_core::{Failure, FailureReason};
use lemma_fs::DataDirLock;
use lemma_http::HttpTransport;
use lemma_provider::ProviderService;
use lemma_session::SessionService;
use lemma_workspace::{CancelToken, EnvironmentService, WorkspaceService};
use tokio::sync::{OwnedRwLockReadGuard, RwLock};
use tokio::{task, time};

use crate::agent::{Agent, ConnectionId};
use crate::catalog_refresh::CatalogRefresh;
use crate::engine_open_error::EngineOpenError;
use crate::logging;
use crate::request::{self, RequestHandler};
use crate::watch::Watch;

const SHUTDOWN_WAIT: Duration = Duration::from_secs(3);

/// Handle to the engine over one exclusively locked data directory (`lemma.lock`,
/// `providers.json`, `auth.db`, `environment.json`, `drafts.json`, `sessions/*.jsonl`,
/// `cache/`, `workspaces/`, `scratch/`, and `logs/`). Clones share one engine.
#[derive(Clone)]
pub struct Engine {
    inner: Arc<EngineInner>,
}

struct EngineInner {
    handler: RequestHandler,
    agent: Arc<Agent>,
    providers: Arc<ProviderService>,
    /// Read by every local call while it runs, and written only by [`Engine::close`].
    local_calls: Arc<RwLock<()>>,
    data_dir_lock: DataDirLock,
}

impl Engine {
    /// Opens the engine over `data_dir`: acquires an exclusive non-blocking OS lock
    /// on `<data_dir>/lemma.lock`, attaches the log file under `<data_dir>/logs`,
    /// opens `providers.json`, `auth.db`, `environment.json`, and `drafts.json`, and lists the sessions of `sessions/*.jsonl`.
    /// With [`CatalogRefresh::Background`] it then starts refreshing the model catalog, without
    /// waiting for it; a `cache/model_registry.json` that cannot be used is ignored in favor of
    /// the bundled snapshot and never fails the startup.
    ///
    /// # Errors
    ///
    /// [`EngineOpenError`] naming the startup step that failed.
    pub async fn open(
        data_dir: &Path,
        catalog_refresh: CatalogRefresh,
    ) -> Result<Self, EngineOpenError> {
        let transport = HttpTransport::new().map_err(EngineOpenError::HttpClient)?;
        Self::open_over(data_dir, transport, catalog_refresh).await
    }

    async fn open_over(
        data_dir: &Path,
        transport: HttpTransport,
        catalog_refresh: CatalogRefresh,
    ) -> Result<Self, EngineOpenError> {
        let data_dir_lock = DataDirLock::acquire(data_dir).map_err(EngineOpenError::DataDirLock)?;
        logging::attach_file(data_dir);
        let client = LlmClient::new(transport.clone());
        let providers = ProviderService::open(data_dir, client, transport.clone())
            .map(Arc::new)
            .map_err(EngineOpenError::Providers)?;
        let environment = EnvironmentService::open(data_dir)
            .map(Arc::new)
            .map_err(EngineOpenError::Environment)?;
        let workspaces = WorkspaceService::open(data_dir)
            .await
            .map_err(EngineOpenError::Workspaces)?;
        let sessions = SessionService::open(data_dir)
            .await
            .map_err(EngineOpenError::Sessions)?;
        let agent = Arc::new(Agent::new(
            sessions,
            workspaces,
            Arc::clone(&providers),
            Arc::clone(&environment),
            transport,
        ));
        let handler = RequestHandler::new(
            Arc::clone(&providers),
            environment,
            Arc::clone(&agent),
            ConnectionId::ENGINE,
        );
        match catalog_refresh {
            CatalogRefresh::Background => providers.start_catalog_refresh().await,
            CatalogRefresh::Disabled => {}
        }
        Ok(Self {
            inner: Arc::new(EngineInner {
                handler,
                agent,
                providers,
                local_calls: Arc::default(),
                data_dir_lock,
            }),
        })
    }

    /// Answers `request` with the [`Reply`] variant of the same name.
    ///
    /// A call that only touches local files finishes once started, even when the returned
    /// future is dropped. A call that reaches the network ([`Request::FetchModels`] and
    /// [`Request::CheckProvider`]) stops with the future or with the engine. Direct calls share
    /// one connection, apart from every [`ClientConnection`](crate::ClientConnection), and control
    /// sessions as that one.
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

    /// Starts a watch of the events of the session `request` names.
    ///
    /// # Errors
    ///
    /// Same as [`Self::watch`].
    pub fn watch_session(
        &self,
        request: WatchSessionRequest,
    ) -> Result<Watch<SessionFrame>, Failure> {
        self.watching(ConnectionId::ENGINE)?.watch_session(request)
    }

    /// Starts a watch of the session list.
    ///
    /// # Errors
    ///
    /// Same as [`Self::watch`].
    pub fn watch_sessions(&self) -> Result<Watch<SessionListFrame>, Failure> {
        Ok(self.watching(ConnectionId::ENGINE)?.watch_sessions())
    }

    /// Starts a watch of `caller` like [`Self::watch`].
    pub(crate) fn watch_as(
        &self,
        caller: ConnectionId,
        request: WatchRequest,
    ) -> Result<Watch, Failure> {
        self.watching(caller)?.watch(request)
    }

    /// The handler that starts the watches of `caller`, unless shutdown has begun.
    fn watching(&self, caller: ConnectionId) -> Result<RequestHandler, Failure> {
        if self.inner.agent.shutdown_token().is_cancelled() {
            return Err(shut_down());
        }
        Ok(self.inner.handler.of(caller))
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
        self.inner.providers.cancel_catalog_refresh();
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

    /// Signals shutdown and waits up to 3 seconds for local calls and active runs to finish.
    /// `lemma.lock` is released once they have, even while other clones remain. Those still
    /// running after the wait keep it held in the background, even once every clone has dropped,
    /// so that no other engine opens a data directory still being written. Closing again is
    /// harmless.
    pub async fn close(&self) {
        self.shutdown();
        if time::timeout(SHUTDOWN_WAIT, self.inner.drain())
            .await
            .is_ok()
        {
            self.inner.data_dir_lock.release();
        } else {
            tracing::warn!(
                "calls or runs did not finish within {SHUTDOWN_WAIT:?}; keeping lemma.lock until they do"
            );
            let inner = Arc::clone(&self.inner);
            task::spawn(async move {
                inner.drain().await;
                inner.data_dir_lock.release();
            });
        }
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
        handler: RequestHandler,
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
        handler: RequestHandler,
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

    /// Cancels the catalog refresh, then waits for local calls before runs, because a call may
    /// still start one.
    async fn drain(&self) {
        self.providers.close().await;
        let _idle = self.local_calls.write().await;
        self.agent.wait_all_idle().await;
    }
}

fn reaches_network(request: &Request) -> bool {
    matches!(request, Request::FetchModels(_) | Request::CheckProvider(_))
}

fn shut_down() -> Failure {
    Failure::new(
        FailureReason::Internal,
        "the engine has shut down".to_owned(),
    )
}

#[cfg(test)]
mod tests {
    mod refresh_shutdown;

    use std::error::Error;
    use std::fmt::{Debug, Write};
    use std::sync::{Arc, Mutex, PoisonError};
    use std::time::Duration;
    use std::{env, fs};

    use tokio::time::{self, Instant};
    use tracing::field::{Field, Visit};
    use tracing::subscriber::set_default;
    use tracing::{Event, Subscriber};
    use tracing_subscriber::layer::{Context, SubscriberExt};
    use uuid::Uuid;

    use super::{CatalogRefresh, Engine, EngineOpenError, SHUTDOWN_WAIT};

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
    async fn a_call_that_never_finishes_delays_closing_by_three_seconds_and_keeps_the_lock()
    -> Result<(), Box<dyn Error>> {
        let events = Arc::new(Mutex::new(Vec::new()));
        let subscriber = tracing_subscriber::registry().with(CapturedEvents(Arc::clone(&events)));
        let _guard = set_default(subscriber);
        let dir = env::temp_dir().join(format!("lemma-stuck-call-{}", Uuid::new_v4()));
        let engine = Engine::open(&dir, CatalogRefresh::Disabled).await?;
        let stuck = engine.inner.admit_local_call();
        assert!(stuck.is_some(), "an open engine admits calls");

        let started = Instant::now();
        engine.close().await;

        assert_eq!(started.elapsed(), SHUTDOWN_WAIT);
        drop(engine);
        let refused = Engine::open(&dir, CatalogRefresh::Disabled).await;
        assert!(
            matches!(refused, Err(EngineOpenError::DataDirLock(_))),
            "{refused:?}"
        );
        drop(stuck);
        time::sleep(Duration::from_millis(1)).await;
        let reopened = Engine::open(&dir, CatalogRefresh::Disabled).await?;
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
