use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use lemma_core::wire::{Provider, SessionListFrame};
use lemma_core::{
    ApiFormat, CapabilityKey, KnownVendor, ModelCapabilityBadge, ModelChoice, ParamControl,
    ParamSpec, ParamState, TurnParams, WebSearchMode,
};
use lemma_surface::{ListedSession, ResolvedVendor, SurfaceInput, SurfaceOutput, TreeRow};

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
    capabilities: &[CapabilityKey],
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
    capabilities: &[CapabilityKey],
    specs: &[ParamSpec],
) -> WebSearchMode {
    lemma_core::web_search_mode_for(chosen, api_format, capabilities, specs)
}

/// Resolves the request parameters `specs` mounts on a model, fitting `stored` session states
/// to their declared domains and falling back to the model's defaults.
#[must_use]
#[expect(clippy::needless_pass_by_value, reason = "UniFFI lifts maps by value")]
#[uniffi::export]
pub fn param_controls(
    api_format: ApiFormat,
    specs: &[ParamSpec],
    stored: HashMap<String, ParamState>,
) -> Vec<ParamControl> {
    lemma_core::param_controls(api_format, specs, &stored)
}

/// Encodes the switched-on `controls` as the parameters of a turn; parameters of the web
/// surface are sent only when `web_search_mode` is [`WebSearchMode::Builtin`].
#[must_use]
#[uniffi::export]
pub fn turn_params(controls: &[ParamControl], web_search_mode: WebSearchMode) -> TurnParams {
    lemma_core::turn_params(controls, web_search_mode)
}

/// Whether `capabilities` holds capability `key`; `false` for unknown keys.
#[must_use]
#[uniffi::export]
pub fn capability_enabled(capabilities: &[CapabilityKey], key: &str) -> bool {
    lemma_core::capability_enabled(capabilities, key)
}

/// Adds capability `key` to `capabilities` or removes it, keeping entries in catalog order; keys
/// `api_format` does not offer leave them unchanged.
#[must_use]
#[uniffi::export]
pub fn with_capability(
    api_format: ApiFormat,
    capabilities: Vec<CapabilityKey>,
    key: &str,
    enabled: bool,
) -> Vec<CapabilityKey> {
    lemma_core::with_capability(api_format, capabilities, key, enabled)
}

/// Capability badges a model displays under `api_format`, in canonical display order.
#[must_use]
#[uniffi::export]
pub fn model_capability_badges(
    api_format: ApiFormat,
    capabilities: &[CapabilityKey],
    specs: &[ParamSpec],
) -> Vec<ModelCapabilityBadge> {
    lemma_core::model_capability_badges(api_format, capabilities, specs)
}

/// Inserts, replaces, or removes parameter `key` in `params`, keeping entries in catalog order.
#[must_use]
#[uniffi::export]
pub fn with_model_param(
    api_format: ApiFormat,
    params: Vec<ParamSpec>,
    key: &str,
    next_spec: Option<ParamSpec>,
) -> Vec<ParamSpec> {
    lemma_core::with_model_param(api_format, params, key, next_spec)
}

/// The vendor of model `model_id`: the declared `vendor`, else the one whose official API
/// `base_url` addresses, else the one the ID names; `None` when nothing names one.
#[must_use]
#[uniffi::export]
pub fn resolve_model_vendor(
    vendor: &str,
    model_id: &str,
    base_url: &str,
) -> Option<ResolvedVendor> {
    lemma_surface::resolve_model_vendor(vendor, model_id, base_url)
}

/// The vendor that `provider_id` names, else the one `name` names.
#[must_use]
#[uniffi::export]
pub fn resolve_provider_vendor(provider_id: &str, name: &str) -> Option<KnownVendor> {
    lemma_surface::resolve_provider_vendor(provider_id, name)
}
