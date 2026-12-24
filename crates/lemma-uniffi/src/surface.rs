use std::sync::{Mutex, MutexGuard, PoisonError};

use lemma_core::wire::{Provider, SessionStatus};
use lemma_core::{ApiFormat, ModelCapabilities, ParamSpec, WebSearchMode};
use lemma_surface::{ModelChoice, SurfaceInput, SurfaceOutput, TreeRow};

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

/// The model to select: `last_used`, the latest reply model on the active path, then `stored`,
/// the saved choice, then the first model `providers` offers; `None` when no provider offers any.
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

/// Whether `incoming` is newer than the last status applied to its session, whose `updated_at`
/// is `existing_updated_at`, absent before the first.
#[must_use]
#[uniffi::export]
pub fn status_update_applies(existing_updated_at: Option<i64>, incoming: &SessionStatus) -> bool {
    lemma_surface::status_update_applies(existing_updated_at, incoming)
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
