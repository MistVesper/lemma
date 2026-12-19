//! Unified provider configuration, compile-time baked presets, API-key sealing,
//! turn parameter binding, and live model connectivity checks.

mod preset;
mod provider_error;
mod provider_model;
mod provider_row;
mod provider_service;
mod violation;
mod web_provider_kind;

pub use provider_error::ProviderError;
pub use provider_model::ProviderModel;
pub use provider_row::ProviderSource;
pub use provider_service::{
    CreateProviderInput, ProviderBinding, ProviderService, ProviderView, UpdateProviderInput,
    UpdateWebInput, WebBackend, WebFunction, WebProviderView, WebSearchBackend,
};
pub use web_provider_kind::{WebProviderKind, WebSearchKind};
