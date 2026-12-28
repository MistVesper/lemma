//! Model and web providers: compile-time baked vendor presets, the settings stored in
//! `providers.json` and their API keys stored in `auth.db`, turn parameter binding, the models.dev
//! model registry, and live connection checks.

mod auth_store;
mod model_registry;
mod models_dev;
mod preset;
mod provider_error;
mod provider_file;
mod provider_model;
mod provider_service;
mod published_model;
mod stored_provider;
mod stored_web_provider;
mod web_provider_kind;

pub use model_registry::{
    ModelRegistry, RegistryBudget, RegistryModel, RegistryProvider, RegistryReasoning,
};
pub use models_dev::fetch_model_registry;
pub use provider_error::ProviderError;
pub use provider_model::ProviderModel;
pub use provider_service::{
    CreateProviderInput, ProviderBinding, ProviderService, ProviderView, UpdateProviderInput,
    UpdateWebInput, WebBackend, WebFunction, WebProviderView, WebSearchBackend,
};
pub use stored_provider::ProviderSource;
pub use web_provider_kind::{WebProviderKind, WebSearchKind};
