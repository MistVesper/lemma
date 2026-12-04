//! Predefined and custom model providers and web providers: configuration, API keys sealed at rest,
//! turn binding, and live model lists through a `crate::model::Connector`.

pub mod crypto;
mod preset;
mod provider_error;
mod provider_service;
mod provider_view;
mod web_provider;

pub use provider_error::ProviderError;
pub use provider_service::{ProviderBinding, ProviderService};
pub use provider_view::{
    CreateCustomInput, ProviderModel, ProviderSource, ProviderView, UpdateCustomInput, UpdatePredefinedInput,
};
pub use web_provider::{UpdateWebInput, WebBackend, WebFunction, WebProviderKind, WebProviderView};
