//! Unified provider configuration, compile-time baked presets, turn parameter
//! binding, and live model connectivity checks.

mod preset;
mod provider_error;
mod provider_file;
mod provider_model;
mod provider_service;
mod published_model;
mod stored_provider;
mod stored_web_provider;
mod web_provider_kind;

pub use provider_error::ProviderError;
pub use provider_model::ProviderModel;
pub use provider_service::{
    CreateProviderInput, ProviderBinding, ProviderService, ProviderView, UpdateProviderInput,
    UpdateWebInput, WebBackend, WebFunction, WebProviderView, WebSearchBackend,
};
pub use stored_provider::ProviderSource;
pub use web_provider_kind::{WebProviderKind, WebSearchKind};
