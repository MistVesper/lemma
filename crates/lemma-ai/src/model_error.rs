use lemma_core::Failure;
use thiserror::Error;

/// Any model call failure, classified into the user-facing [`Failure`] it surfaces as.
#[derive(Debug, Clone, PartialEq, Error)]
#[error("{}", failure.detail)]
pub struct ModelError {
    /// Reason and English diagnostic of the failure.
    pub failure: Failure,
}

impl ModelError {
    /// Creates an error carrying `failure`.
    #[must_use]
    pub fn new(failure: Failure) -> Self {
        Self { failure }
    }
}

impl From<Failure> for ModelError {
    fn from(failure: Failure) -> Self {
        Self::new(failure)
    }
}
