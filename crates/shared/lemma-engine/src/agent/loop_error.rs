use thiserror::Error;

use crate::session::SessionError;

/// Failure that ends a turn.
#[derive(Debug, Error)]
pub enum LoopError {
    /// The model stream failed; the step's message carries the failure.
    #[error("model error: {0}")]
    Model(String),
    #[error("store error: {0}")]
    Store(String),
    /// The session or a message on its context path is absent.
    #[error("not found: {0}")]
    NotFound(String),
}

impl From<SessionError> for LoopError {
    fn from(err: SessionError) -> Self {
        match err {
            SessionError::Missing(message) => Self::NotFound(message),
            other => Self::Store(other.to_string()),
        }
    }
}
