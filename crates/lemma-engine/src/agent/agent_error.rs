use lemma_provider::ProviderError;
use lemma_session::SessionError;
use lemma_workspace::WorkspaceError;
use thiserror::Error;

/// Failure starting a turn or mutating a session through [`crate::agent::Agent`].
#[derive(Debug, Error)]
pub enum AgentError {
    /// The message content is empty after trimming.
    #[error("content required")]
    ContentRequired,
    /// The model id is empty after trimming.
    #[error("model required")]
    ModelRequired,
    /// The provider is absent.
    #[error("provider not found")]
    ProviderNotFound,
    /// The provider domain failed, e.g. the provider does not list the model.
    #[error("provider: {0}")]
    Provider(ProviderError),
    /// The session is absent.
    #[error("session not found")]
    SessionNotFound,
    /// Target message is absent from the session.
    #[error("message not found")]
    MessageNotFound,
    /// Target message cannot serve as a branch parent or leaf boundary.
    #[error("invalid branch point")]
    InvalidBranchPoint,
    /// The session already has a running turn.
    #[error("session already has a running turn")]
    SessionBusy,
    /// The session store failed.
    #[error("store: {0}")]
    Store(String),
    /// The directory is not an absolute path to an existing directory, or a bound one no longer
    /// exists.
    #[error("directory not found: {0}")]
    DirectoryNotFound(String),
    /// The directory is the data directory or a path inside it outside `workspaces/<name>`.
    #[error("protected directory inside the data directory: {0}")]
    DataDirForbidden(String),
    /// The scratch directory of the session, or a directory its commands use as `HOME`, could
    /// not be created.
    #[error("create session directory: {0}")]
    GeneratedDirectory(String),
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
            other @ (SessionError::TitleRequired
            | SessionError::Missing(_)
            | SessionError::Store(_)) => Self::Store(other.to_string()),
        }
    }
}

impl From<WorkspaceError> for AgentError {
    fn from(err: WorkspaceError) -> Self {
        match err {
            WorkspaceError::DirectoryNotFound(dir) => Self::DirectoryNotFound(dir),
            WorkspaceError::DataDirForbidden(dir) => Self::DataDirForbidden(dir),
            other @ (WorkspaceError::InvalidName(_)
            | WorkspaceError::NotFound
            | WorkspaceError::InUse
            | WorkspaceError::Store(_)) => Self::Store(other.to_string()),
        }
    }
}
