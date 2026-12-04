use thiserror::Error;

use crate::provider::ProviderError;
use crate::session::SessionError;

/// Failure that keeps a turn from starting.
#[derive(Debug, Error)]
pub enum AgentError {
    #[error("content required")]
    ContentRequired,
    #[error("model required")]
    ModelRequired,
    #[error("provider not found")]
    ProviderNotFound,
    /// The provider domain failed, such as opening the API key.
    #[error("provider: {0}")]
    Provider(ProviderError),
    #[error("session not found")]
    SessionNotFound,
    /// The branch target is absent from the session.
    #[error("message not found")]
    MessageNotFound,
    #[error("invalid branch point")]
    InvalidBranchPoint,
    #[error("session already has a running turn")]
    SessionBusy,
    /// The session database failed.
    #[error("store: {0}")]
    Store(String),
    /// The directory the session is bound to no longer exists.
    #[error("directory not found: {0}")]
    DirectoryNotFound(String),
    #[error("create workspace: {0}")]
    Workspace(String),
}

impl From<ProviderError> for AgentError {
    fn from(err: ProviderError) -> Self {
        match err {
            ProviderError::NotFound => Self::ProviderNotFound,
            other => Self::Provider(other),
        }
    }
}

impl From<SessionError> for AgentError {
    fn from(err: SessionError) -> Self {
        match err {
            SessionError::NotFound => Self::SessionNotFound,
            SessionError::MessageNotFound => Self::MessageNotFound,
            SessionError::InvalidBranchPoint => Self::InvalidBranchPoint,
            other => Self::Store(other.to_string()),
        }
    }
}
