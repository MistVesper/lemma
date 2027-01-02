use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::time::SystemTime;
use std::{fs, io};

use lemma_http::HttpTransport;
use tokio::sync::{Mutex as AsyncMutex, OnceCell};
use tokio::task::{self, JoinHandle};
use tokio::time::{self, Instant};
use tokio_util::sync::CancellationToken;

use crate::catalog_file::CatalogFile;
use crate::catalog_refresh::{AttemptOutcome, Refresh, RefreshRejection};
use crate::model_registry::ModelRegistry;
use crate::models_dev::{self, RegistryUpdate};

/// Model metadata that reads answer from local data, refreshed from models.dev by a background
/// worker. Dropping the catalog cancels the worker without waiting for it.
pub(crate) struct ModelCatalog {
    shared: Arc<Shared>,
    /// Locked until the worker has ended by every [`Self::close`].
    worker: AsyncMutex<Option<JoinHandle<()>>>,
}

struct Shared {
    cache_path: PathBuf,
    transport: HttpTransport,
    /// Loaded by the first read or by the worker.
    active: OnceCell<RwLock<Snapshot>>,
    refresh: Mutex<Refresh>,
    closing: CancellationToken,
}

/// The registry that reads use.
#[derive(Clone)]
struct Snapshot {
    registry: Arc<ModelRegistry>,
    origin: Origin,
    fetched_at: SystemTime,
    etag: Option<String>,
}

#[derive(Debug, Clone, Copy)]
enum Origin {
    /// Compiled into this build.
    Bundled,
    /// Downloaded by this process or an earlier one.
    Cache,
}

impl ModelCatalog {
    /// A catalog cached under `data_dir`, which the first read loads.
    pub(crate) fn new(data_dir: &Path, transport: HttpTransport) -> Self {
        Self {
            shared: Arc::new(Shared {
                cache_path: data_dir.join("cache").join("model_registry.json"),
                transport,
                active: OnceCell::new(),
                refresh: Mutex::new(Refresh::Idle),
                closing: CancellationToken::new(),
            }),
            worker: AsyncMutex::new(None),
        }
    }

    /// The current registry, or `None` when the bundled snapshot cannot be loaded.
    pub(crate) async fn registry(&self) -> Option<Arc<ModelRegistry>> {
        match self.shared.active().await {
            Ok(active) => Some(read(active).registry),
            Err(error) => {
                tracing::error!(%error, "model catalog unavailable");
                None
            }
        }
    }

    /// Starts the worker unless it has been started or the catalog is closed.
    pub(crate) async fn start_refresh(&self) {
        let mut worker = self.worker.lock().await;
        if worker.is_none() && !self.shared.closing.is_cancelled() {
            *worker = Some(task::spawn(Arc::clone(&self.shared).run()));
        }
    }

    /// Cancels the worker without waiting for it; it cannot be started again.
    pub(crate) fn cancel_refresh(&self) {
        self.shared.closing.cancel();
    }

    /// Cancels the worker and waits until it has ended. When the returned future is dropped, the
    /// next call resumes waiting.
    pub(crate) async fn close(&self) {
        self.cancel_refresh();
        let mut worker = self.worker.lock().await;
        if let Some(running) = worker.as_mut() {
            if let Err(error) = running.await {
                tracing::error!(%error, "model catalog refresh ended abnormally");
            }
            *worker = None;
        }
        self.shared.set_refresh(|_| Ok(Refresh::Closed)).ok();
    }
}

impl Drop for ModelCatalog {
    fn drop(&mut self) {
        self.cancel_refresh();
    }
}

impl Shared {
    async fn active(&self) -> io::Result<&RwLock<Snapshot>> {
        self.active
            .get_or_try_init(|| async {
                let cache_path = self.cache_path.clone();
                let snapshot = task::spawn_blocking(move || Snapshot::load(&cache_path)).await??;
                Ok(RwLock::new(snapshot))
            })
            .await
    }

    /// Refreshes now and at every [`Refresh::next_attempt`] until the catalog closes.
    async fn run(self: Arc<Self>) {
        let active = match self.active().await {
            Ok(active) => active,
            Err(error) => {
                tracing::error!(%error, "model catalog unavailable; it is not refreshed");
                return;
            }
        };
        let mut attempt = 0;
        while !self.closing.is_cancelled() {
            attempt += 1;
            self.refresh(active, attempt).await;
            let next_attempt = self.refresh_state().next_attempt(Instant::now());
            tokio::select! {
                biased;
                () = self.closing.cancelled() => {}
                () = time::sleep_until(next_attempt) => {}
            }
        }
    }

    async fn refresh(&self, active: &RwLock<Snapshot>, attempt: u64) {
        if let Err(rejection) = self.set_refresh(|state| state.begin(attempt, Instant::now())) {
            tracing::debug!(%rejection, "model catalog refresh skipped");
            return;
        }
        let etag = read(active).etag;
        let answer = tokio::select! {
            biased;
            () = self.closing.cancelled() => return,
            answer = models_dev::revalidate_registry(&self.transport, etag) => answer,
        };
        let (registry, etag) = match answer {
            Ok(RegistryUpdate::Unchanged) => {
                self.settle(attempt, AttemptOutcome::Succeeded);
                return;
            }
            Ok(RegistryUpdate::Published { registry, etag }) => (Arc::new(registry), etag),
            Err(failure) => {
                tracing::warn!(error = %failure.detail, "model catalog refresh failed");
                let outcome = AttemptOutcome::Failed { at: Instant::now() };
                self.settle(attempt, outcome);
                return;
            }
        };
        let file = CatalogFile::new(registry, SystemTime::now(), etag);
        let next = Snapshot::new(&file, Origin::Cache);
        if self.closing.is_cancelled() {
            return;
        }
        self.persist(file).await;
        if !self.closing.is_cancelled() && self.settle(attempt, AttemptOutcome::Succeeded) {
            *active.write().unwrap_or_else(PoisonError::into_inner) = next;
        }
    }

    /// Writes `file` to the cache; the refreshed registry is used even when that fails.
    async fn persist(&self, file: CatalogFile) {
        let cache_path = self.cache_path.clone();
        let written = task::spawn_blocking(move || {
            if let Some(directory) = cache_path.parent() {
                fs::create_dir_all(directory)?;
            }
            lemma_fs::write_json(&cache_path, &file)
        });
        let written = written.await.map_err(io::Error::from).flatten();
        if let Err(error) = written {
            tracing::warn!(%error, "model catalog not cached");
        }
    }

    fn refresh_state(&self) -> Refresh {
        *self.refresh.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Ends `attempt` and returns whether its result counts.
    fn settle(&self, attempt: u64, outcome: AttemptOutcome) -> bool {
        self.set_refresh(|state| state.settle(attempt, outcome))
            .inspect_err(|rejection| tracing::debug!(%rejection, "model catalog result dropped"))
            .is_ok()
    }

    fn set_refresh(
        &self,
        transition: impl FnOnce(Refresh) -> Result<Refresh, RefreshRejection>,
    ) -> Result<(), RefreshRejection> {
        let mut state = self.refresh.lock().unwrap_or_else(PoisonError::into_inner);
        *state = transition(*state)?;
        Ok(())
    }
}

impl Snapshot {
    fn new(file: &CatalogFile, origin: Origin) -> Self {
        Self {
            registry: Arc::clone(&file.registry),
            origin,
            fetched_at: file.fetched_at,
            etag: file.etag.clone(),
        }
    }

    /// The newer of the bundled snapshot and the cache. An unusable cache is logged and kept.
    fn load(cache_path: &Path) -> io::Result<Self> {
        let bundled = Self::new(&CatalogFile::bundled()?, Origin::Bundled);
        let cached = match CatalogFile::read(cache_path) {
            Ok(file) => Some(Self::new(&file, Origin::Cache)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => {
                tracing::warn!(%error, path = %cache_path.display(), "model catalog cache ignored");
                None
            }
        };
        let loaded = cached
            .filter(|cached| cached.fetched_at >= bundled.fetched_at)
            .unwrap_or(bundled);
        tracing::debug!(origin = ?loaded.origin, fetched_at = ?loaded.fetched_at, "model catalog loaded");
        Ok(loaded)
    }
}

fn read(active: &RwLock<Snapshot>) -> Snapshot {
    active
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}
