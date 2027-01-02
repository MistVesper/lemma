//! Model and web providers: compile-time baked vendor presets, the changed settings stored in
//! `providers.json` and the API keys stored in `auth.db`, turn parameter binding, the catalog of
//! models.dev model metadata, and live connection checks.

mod auth_store;
mod catalog_file;
mod catalog_refresh;
mod model_catalog;
mod model_registry;
mod models_dev;
mod preset;
mod provider_error;
mod provider_file;
mod provider_model;
mod provider_service;
mod published_model;
mod release_date;
mod stored_provider;
mod stored_web_provider;
mod web_provider_kind;

pub use catalog_file::CatalogFile;
pub use model_registry::{
    ModelRegistry, RegistryBudget, RegistryModel, RegistryProvider, RegistryReasoning,
};
pub use models_dev::fetch_catalog;
pub use provider_error::ProviderError;
pub use provider_model::ProviderModel;
pub use provider_service::{
    CreateProviderInput, ProviderBinding, ProviderEndpointView, ProviderService, ProviderView,
    UpdateEndpointInput, UpdateWebInput, WebBackend, WebFunction, WebProviderView,
    WebSearchBackend,
};
pub use web_provider_kind::{WebProviderKind, WebSearchKind};
