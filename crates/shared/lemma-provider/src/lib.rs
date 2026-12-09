//! Unified provider configuration, preset seeding and reset, API-key sealing,
//! turn capability binding, and live model checks through `lemma_model::Connector`.
//!
//! # Provider invariants
//!
//! - **Unified rows and preset seeding:** every `providers` row stores one
//!   `ApiFormat`, `base_url`, path overrides, sealed `api_key`, `enabled`, and
//!   `models` list; [`ProviderService::list`] inserts missing predefined rows
//!   with curated defaults, and [`ProviderService::reset`] restores a
//!   predefined row's defaults while keeping `api_key` and `enabled`.
//! - **Layer-1 capability intersection:** [`ProviderService::bind`] intersects
//!   per-turn [`lemma_model::RequestOptions`] and [`lemma_model::WebSearchMode`]
//!   with the selected model's configured [`ModelFeatures`], stripping
//!   unmounted or disallowed values before adapter execution.
//! - **Key sealing and web ordering:** nonempty API keys are sealed with
//!   AES-256-GCM via `lemma-crypto`; clearing a predefined or web provider's
//!   key disables it atomically, and [`ProviderService::web_search_backends`] /
//!   [`ProviderService::web_fetch_backends`] return enabled backends ordered by
//!   `search_rank` / `fetch_rank`.

mod preset;
mod preset_models;
mod provider_error;
mod provider_model;
mod provider_row;
mod provider_service;
mod web_provider_kind;

pub use provider_error::ProviderError;
pub use provider_model::{ModelFeatures, ProviderModel};
pub use provider_row::ProviderSource;
pub use provider_service::{
    CreateProviderInput, ProviderBinding, ProviderService, ProviderView, UpdateProviderInput,
    UpdateWebInput, WebBackend, WebFunction, WebProviderView, WebSearchBackend,
};
pub use web_provider_kind::{WebProviderKind, WebSearchKind};
