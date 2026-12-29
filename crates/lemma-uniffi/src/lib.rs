//! UniFFI facade for Android: the engine answering calls and watches in process
//! over a data directory, and the view state of the open session and the session list.

mod platform_verifier;
mod surface;

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};

use lemma_core::Failure;
use lemma_core::wire::{
    Reply, Request, SessionFrame, SessionListFrame, WatchFrame, WatchRequest, WatchSessionRequest,
};
use lemma_engine::logging::{Console, install};
use lemma_engine::{Engine, Watch};
use thiserror::Error;

pub use surface::{
    SessionList, SessionSurface, offers_builtin_web_search, pick_model, reconnect_delay_ms,
    web_search_mode_for,
};

uniffi::setup_scaffolding!();

/// Failures of the engine facade.
#[derive(Debug, Error, uniffi::Error)]
pub enum EngineError {
    /// A startup step of [`LemmaEngine::open`] failed.
    #[error("{detail}")]
    Open {
        /// The startup step that failed.
        detail: String,
    },
    /// The engine has been shut down.
    #[error("the engine is closed")]
    Closed,
    /// The engine rejected the call or refused to start the watch.
    #[error("{failure:?}")]
    Failed {
        /// The failure clients show.
        failure: Failure,
    },
}

/// The engine answering calls and watches in process over one data directory.
#[derive(Debug, uniffi::Object)]
pub struct LemmaEngine {
    engine: Mutex<Option<Engine>>,
}

#[uniffi::export(async_runtime = "tokio")]
impl LemmaEngine {
    /// Opens the engine over `data_dir`.
    ///
    /// # Errors
    ///
    /// [`EngineError::Open`] naming the startup step that failed.
    #[uniffi::constructor]
    pub async fn open(data_dir: String) -> Result<Self, EngineError> {
        install_console();
        Engine::open(Path::new(&data_dir))
            .await
            .map(|engine| Self {
                engine: Mutex::new(Some(engine)),
            })
            .map_err(|e| {
                tracing::error!(error = %e, "engine startup failed");
                EngineError::Open {
                    detail: e.to_string(),
                }
            })
    }

    /// Answers `request` with the [`Reply`] variant of the same name.
    ///
    /// # Errors
    ///
    /// [`EngineError::Closed`] once [`Self::shutdown`] has taken the engine, and
    /// [`EngineError::Failed`] with the failure clients show otherwise.
    pub async fn call(&self, request: Request) -> Result<Reply, EngineError> {
        let engine = self.engine().ok_or(EngineError::Closed)?;
        engine
            .call(request)
            .await
            .map_err(|failure| EngineError::Failed { failure })
    }

    /// Starts a watch of the events of the session `request` names.
    ///
    /// # Errors
    ///
    /// [`EngineError::Closed`] once [`Self::shutdown`] has taken the engine, and
    /// [`EngineError::Failed`] with the failure clients show otherwise.
    pub fn watch_session(
        &self,
        request: WatchSessionRequest,
    ) -> Result<Arc<SessionWatch>, EngineError> {
        let engine = self.engine().ok_or(EngineError::Closed)?;
        engine
            .watch(WatchRequest::WatchSession(request))
            .map(|watch| Arc::new(SessionWatch { watch }))
            .map_err(|failure| EngineError::Failed { failure })
    }

    /// Starts a watch of the session list.
    ///
    /// # Errors
    ///
    /// [`EngineError::Closed`] once [`Self::shutdown`] has taken the engine, and
    /// [`EngineError::Failed`] with the failure clients show otherwise.
    pub fn watch_sessions(&self) -> Result<Arc<SessionListWatch>, EngineError> {
        let engine = self.engine().ok_or(EngineError::Closed)?;
        engine
            .watch(WatchRequest::WatchSessions)
            .map(|watch| Arc::new(SessionListWatch { watch }))
            .map_err(|failure| EngineError::Failed { failure })
    }

    /// Stops every run and watch, rejects later calls, and closes the engine
    /// ([`Engine::close`]).
    pub async fn shutdown(&self) {
        let engine = self
            .engine
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some(engine) = engine {
            engine.close().await;
        }
    }
}

impl LemmaEngine {
    /// Clones the engine under a short lock, so that no lock is held across an `.await`.
    fn engine(&self) -> Option<Engine> {
        self.engine
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// A watch of one session's events; dropping it ends the watch.
#[derive(Debug, uniffi::Object)]
pub struct SessionWatch {
    watch: Watch,
}

#[uniffi::export(async_runtime = "tokio")]
impl SessionWatch {
    /// Waits for the next batch of events; `None` once the watch has ended.
    pub async fn next(&self) -> Option<SessionFrame> {
        match self.watch.next().await {
            Some(WatchFrame::WatchSession(frame)) => Some(frame),
            Some(WatchFrame::WatchSessions(_)) | None => None,
        }
    }
}

/// A watch of the session list; dropping it ends the watch.
#[derive(Debug, uniffi::Object)]
pub struct SessionListWatch {
    watch: Watch,
}

#[uniffi::export(async_runtime = "tokio")]
impl SessionListWatch {
    /// Waits for the complete list, then for each batch of changes; `None` once the watch has
    /// ended.
    pub async fn next(&self) -> Option<SessionListFrame> {
        match self.watch.next().await {
            Some(WatchFrame::WatchSessions(frame)) => Some(frame),
            Some(WatchFrame::WatchSession(_)) | None => None,
        }
    }
}

#[cfg(target_os = "android")]
fn install_console() {
    install(Console::Logcat);
}

#[cfg(not(target_os = "android"))]
fn install_console() {
    install(Console::Stderr);
}
