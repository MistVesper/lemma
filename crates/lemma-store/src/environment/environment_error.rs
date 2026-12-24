use std::io;

use lemma_core::FieldViolation;
use thiserror::Error;

/// Errors surfaced by the execution environment domain.
#[derive(Debug, Error)]
pub enum EnvironmentError {
    /// One or more rows broke a rule; every violation is listed in form order.
    #[error("invalid environment")]
    Invalid(Vec<FieldViolation>),
    /// `environment.json` could not be read, parsed, or written.
    #[error("environment store: {0}")]
    Store(String),
}

impl From<io::Error> for EnvironmentError {
    fn from(e: io::Error) -> Self {
        Self::Store(e.to_string())
    }
}
