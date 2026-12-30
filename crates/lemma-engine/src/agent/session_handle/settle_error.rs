use lemma_session::SessionError;
use thiserror::Error;

/// Why what a run reports was not applied.
#[derive(Debug, Error)]
pub(crate) enum SettleError {
    /// The session has no active run, and only the task of an active run may report.
    #[error("the session has no active run")]
    NoActiveRun,
    /// The session log or tree failed.
    #[error(transparent)]
    Session(#[from] SessionError),
}
