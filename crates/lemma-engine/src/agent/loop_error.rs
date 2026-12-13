use thiserror::Error;

use lemma_store::session::SessionError;

#[derive(Debug, Error)]
pub(crate) enum LoopError {
    #[error("store error: {0}")]
    Store(String),
    #[error("not found: {0}")]
    NotFound(String),
}

impl From<SessionError> for LoopError {
    fn from(err: SessionError) -> Self {
        match err {
            SessionError::Missing(e) => Self::NotFound(e),
            other => Self::Store(other.to_string()),
        }
    }
}
