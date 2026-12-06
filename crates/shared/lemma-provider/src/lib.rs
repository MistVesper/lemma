//! Predefined and custom provider configuration, API-key sealing, turn
//! binding, and live model lists through a `lemma_model::Connector`.
//!
//! # Provider invariants
//!
//! - **Predefined and web seeding:** predefined provider metadata and model
//!   capabilities live in code while `providers` rows store sealed API keys,
//!   `enabled`, and default `api_format`; [`ProviderService::list`] and
//!   [`ProviderService::list_web`] insert missing predefined and web provider
//!   rows automatically.
//! - **API format stickiness:** [`ProviderService::bind`] uses a custom
//!   provider's single format, and for a predefined provider reuses
//!   `previous_api_format` (from the nearest assistant message on the context
//!   path) when the preset serves it, falling back to its stored default.
//! - **Key sealing and web ordering:** nonempty API keys are sealed with
//!   AES-256-GCM via `lemma-crypto`; clearing a web provider's key disables it
//!   atomically, and [`ProviderService::web_search_backends`] /
//!   [`ProviderService::web_fetch_backends`] return enabled backends with keys
//!   (or keyless `native` fetch) ordered by `search_rank` / `fetch_rank`.

mod preset;
mod provider_error;
mod provider_model;
mod provider_row;
mod provider_service;
mod web_provider_kind;

pub use provider_error::ProviderError;
pub use provider_model::ProviderModel;
pub use provider_service::{
    CreateCustomInput, CustomProviderView, PredefinedProviderView, ProviderBinding,
    ProviderService, ProviderView, UpdateCustomInput, UpdatePredefinedInput, UpdateWebInput,
    WebBackend, WebFunction, WebProviderView, WebSearchBackend,
};
pub use web_provider_kind::{WebProviderKind, WebSearchKind};
