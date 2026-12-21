#![deny(clippy::wildcard_enum_match_arm)]

use lemma_core::{Failure, FailureReason};
use lemma_store::session::SessionError;
use thiserror::Error;

#[derive(Debug, Error)]
pub(crate) enum LoopError {
    #[error("store error: {0}")]
    Store(String),
    #[error("not found: {0}")]
    NotFound(String),
}

impl LoopError {
    /// The failure this loop error surfaces as; no user can fix a session store or tree fault.
    pub(crate) fn failure(&self) -> Failure {
        match self {
            Self::Store(_) | Self::NotFound(_) => {
                Failure::new(FailureReason::Internal, self.to_string())
            }
        }
    }
}

impl From<SessionError> for LoopError {
    fn from(err: SessionError) -> Self {
        match err {
            SessionError::Missing(e) => Self::NotFound(e),
            other @ (SessionError::TitleRequired
            | SessionError::NotFound
            | SessionError::MessageNotFound
            | SessionError::InvalidBranchPoint
            | SessionError::DirectoryNotFound(_)
            | SessionError::Store(_)) => Self::Store(other.to_string()),
        }
    }
}
