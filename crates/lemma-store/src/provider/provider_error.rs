use lemma_core::ParamValidationError;
use thiserror::Error;

use crate::crypto::CryptoError;
use crate::db::DbOpenError;

/// Errors surfaced by the provider domain.
#[derive(Debug, Error)]
pub enum ProviderError {
    /// A required field was empty after trimming.
    #[error("provider fields required")]
    FieldsRequired,
    /// The identifier is empty or contains characters outside printable ASCII (0x20–0x7E).
    #[error("provider identifier invalid")]
    IdentifierInvalid,
    /// The identifier is already used by another custom provider.
    #[error("provider identifier taken")]
    IdentifierTaken,
    /// The base URL does not start with `http://` or `https://` or contains whitespace.
    #[error("provider base url invalid")]
    BaseUrlInvalid,
    /// One or more model parameters violated the format's parameter catalog schema.
    #[error("{0}")]
    ModelParamsInvalid(#[from] ParamValidationError),
    /// Enabling a key-authenticated provider requires a saved API key.
    #[error("provider key required")]
    KeyRequired,
    /// A connectivity check omitted the model ID.
    #[error("model required")]
    ModelRequired,
    /// Target provider is absent.
    #[error("provider not found")]
    NotFound,
    /// Sealing or opening a stored API key failed.
    #[error("crypto: {0}")]
    Crypto(CryptoError),
    /// The database failed.
    #[error("store: {0}")]
    Store(String),
    /// Fetching the live model list failed.
    #[error("fetch models: {0}")]
    Fetch(String),
    /// A connectivity check reached no answer from the model.
    #[error("check: {0}")]
    Check(String),
}

impl From<DbOpenError> for ProviderError {
    #[doc(hidden)]
    fn from(err: DbOpenError) -> Self {
        Self::Store(err.to_string())
    }
}

impl From<sqlx::Error> for ProviderError {
    fn from(e: sqlx::Error) -> Self {
        Self::Store(e.to_string())
    }
}
