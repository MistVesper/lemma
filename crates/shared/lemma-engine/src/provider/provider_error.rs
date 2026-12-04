use thiserror::Error;

use crate::provider::crypto::CryptoError;

#[derive(Debug, Error)]
pub enum ProviderError {
    #[error("provider fields required")]
    FieldsRequired,
    /// The identifier is empty or holds characters outside printable ASCII.
    #[error("provider identifier invalid")]
    IdentifierInvalid,
    #[error("provider identifier taken")]
    IdentifierTaken,
    #[error("provider base url invalid")]
    BaseUrlInvalid,
    #[error("api format invalid")]
    ApiFormatInvalid,
    /// An enabled provider that authenticates with a key needs a saved key.
    #[error("provider key required")]
    KeyRequired,
    #[error("model required")]
    ModelRequired,
    #[error("provider not found")]
    NotFound,
    #[error("crypto: {0}")]
    Crypto(CryptoError),
    #[error("store: {0}")]
    Store(String),
    #[error("fetch models: {0}")]
    Fetch(String),
    /// A connectivity check got no answer from the model.
    #[error("check: {0}")]
    Check(String),
}

impl From<sqlx::Error> for ProviderError {
    fn from(e: sqlx::Error) -> Self {
        Self::Store(e.to_string())
    }
}
