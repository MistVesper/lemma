use std::sync::{Mutex, MutexGuard, PoisonError};

use lemma_core::wire::{Provider, SessionListFrame};
use lemma_core::{ApiFormat, ModelCapabilities, ParamSpec, WebSearchMode};
use lemma_surface::{ListedSession, ModelChoice, SurfaceInput, SurfaceOutput, TreeRow};

/// View state of one open session.
///
/// The client creates one surface per opened session, applies [`SurfaceInput::Load`] first, and
/// performs the effects of every output in order.
#[derive(Debug, uniffi::Object)]
pub struct SessionSurface {
    surface: Mutex<lemma_surface::SessionSurface>,
}

#[uniffi::export]
impl SessionSurface {
    /// Creates the surface of session `session_id` before anything is loaded.
    #[must_use]
    #[uniffi::constructor]
    pub fn new(session_id: String) -> Self {
        Self {
            surface: Mutex::new(lemma_surface::SessionSurface::new(session_id)),
        }
    }

    /// Applies `input` at `now_ms`, milliseconds since the Unix epoch, and returns what changed
    /// and what the client does next.
    #[must_use = "the output carries effects the client has to perform"]
    pub fn apply(&self, input: SurfaceInput, now_ms: i64) -> SurfaceOutput {
        self.surface().apply(input, now_ms)
    }

    /// The rows of the session tree, from the roots down with the active path first at every
    /// fork. Messages the engine has not settled are absent.
    #[must_use]
    pub fn tree(&self) -> Vec<TreeRow> {
        self.surface().tree()
    }
}

impl SessionSurface {
    fn surface(&self) -> MutexGuard<'_, lemma_surface::SessionSurface> {
        self.surface.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The session list a client shows, kept up to date by the frames of a [`SessionListWatch`].
///
/// One list outlives the watches a client opens one after another.
///
/// [`SessionListWatch`]: crate::SessionListWatch
#[derive(Debug, Default, uniffi::Object)]
pub struct SessionList {
    list: Mutex<lemma_surface::SessionList>,
}

#[uniffi::export]
impl SessionList {
    /// Creates the list before any frame has arrived.
    #[must_use]
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `frame` and returns the whole list, most recently updated first. A run that ends
    /// marks its session unless that session is open.
    pub fn apply(&self, frame: SessionListFrame) -> Vec<ListedSession> {
        self.list().apply(frame)
    }

    /// Makes `open_session_id` the open session, or none, removes the mark its ended run left,
    /// and returns the whole list.
    pub fn select(&self, open_session_id: Option<String>) -> Vec<ListedSession> {
        self.list().select(open_session_id)
    }
}

impl SessionList {
    fn list(&self) -> MutexGuard<'_, lemma_surface::SessionList> {
        self.list.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The model to select: `last_used`, the latest reply model on the active path, then `stored`,
/// the saved choice, then the first model the endpoints of `providers` offer; `None` when
/// no endpoint offers any.
#[must_use]
#[expect(
    clippy::needless_pass_by_value,
    reason = "UniFFI lifts optional records by value"
)]
#[uniffi::export]
pub fn pick_model(
    providers: &[Provider],
    last_used: Option<ModelChoice>,
    stored: Option<ModelChoice>,
) -> Option<ModelChoice> {
    lemma_surface::pick_model(providers, last_used.as_ref(), stored.as_ref())
}

/// Milliseconds to wait before reconnecting a watch after `attempt` failures in a row: 500 for
/// the first, doubling per failure up to 10,000.
#[must_use]
#[uniffi::export]
pub fn reconnect_delay_ms(attempt: i32) -> i64 {
    lemma_surface::reconnect_delay_ms(attempt)
}

/// Whether a model mounts the built-in web search its vendor offers under `api_format`.
#[must_use]
#[uniffi::export]
pub fn offers_builtin_web_search(
    api_format: ApiFormat,
    capabilities: ModelCapabilities,
    specs: &[ParamSpec],
) -> bool {
    lemma_core::offers_builtin_web_search(api_format, capabilities, specs)
}

/// The web search mode of a turn: `chosen` while the model supports it, else local tools for a
/// model that calls tools and off for the rest.
#[must_use]
#[uniffi::export]
pub fn web_search_mode_for(
    chosen: Option<WebSearchMode>,
    api_format: ApiFormat,
    capabilities: ModelCapabilities,
    specs: &[ParamSpec],
) -> WebSearchMode {
    lemma_core::web_search_mode_for(chosen, api_format, capabilities, specs)
}
