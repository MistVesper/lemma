use std::io;

use lemma_core::{Failure, FieldViolation, ParamValidationError};
use thiserror::Error;

/// Errors surfaced by the provider domain.
#[derive(Debug, Error)]
pub enum ProviderError {
    /// One or more input fields broke a rule; every violation is listed in form order.
    #[error("invalid provider input")]
    Invalid(Vec<FieldViolation>),
    /// The identifier is already used by another custom provider.
    #[error("provider identifier taken")]
    IdentifierTaken,
    /// An input no client can produce: a model parameter outside the format's parameter
    /// catalog schema, or an API format the provider does not support.
    #[error("{0}")]
    ModelParamsInvalid(#[from] ParamValidationError),
    /// Enabling a key-authenticated provider requires a saved API key.
    #[error("provider key required")]
    KeyRequired,
    /// A connectivity check omitted the model ID.
    #[error("model required")]
    ModelRequired,
    /// The model is absent from its provider's stored model list.
    #[error("model not found")]
    ModelNotFound,
    /// Target provider is absent.
    #[error("provider not found")]
    NotFound,
    /// `providers.json` could not be read, parsed, or written.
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
