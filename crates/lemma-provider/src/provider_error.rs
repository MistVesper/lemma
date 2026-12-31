use std::io;

use lemma_core::{Failure, FieldViolation, ParamValidationError};
use thiserror::Error;

/// Errors surfaced by the provider domain.
#[derive(Debug, Error)]
pub enum ProviderError {
    /// One or more input fields broke a rule; every violation is listed in form order.
    #[error("invalid provider input")]
    Invalid(Vec<FieldViolation>),
    /// The id is already used by a built-in or custom provider.
    #[error("provider identifier taken")]
    IdentifierTaken,
    /// The custom provider already has an endpoint for the API format, which no client offers to
    /// add again.
    #[error("provider endpoint exists")]
    EndpointExists,
    /// The endpoint is the only one of its custom provider, which no client offers to remove.
    #[error("last provider endpoint")]
    LastEndpoint,
    /// A model parameter outside the format's parameter catalog schema, which no client can
    /// produce.
    #[error("{0}")]
    ModelParamsInvalid(#[from] ParamValidationError),
    /// Enabling a key-authenticated endpoint requires a saved API key.
    #[error("provider key required")]
    KeyRequired,
    /// A required endpoint or model ID was omitted.
    #[error("model required")]
    ModelRequired,
    /// The model is absent from its endpoint's model list or not enabled.
    #[error("model not found")]
    ModelNotFound,
    /// Target provider or endpoint is absent, or not of the kind the operation applies to.
    #[error("provider not found")]
    NotFound,
    /// `providers.json` or `auth.db` could not be read, parsed, or written.
    #[error("store: {0}")]
    Store(String),
    /// Fetching the live model list failed as the adapter classified it.
    #[error("fetch models: {}", .0.detail)]
    Fetch(Failure),
    /// A connectivity check reached no usable answer from the model.
    #[error("check: {}", .0.detail)]
    Check(Failure),
}

impl From<io::Error> for ProviderError {
    fn from(e: io::Error) -> Self {
        Self::Store(e.to_string())
    }
}
