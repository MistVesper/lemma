use std::io;

use lemma_store::session::SessionError;
use tokio::task;

/// Runs `change`, which owns the session it changes, in its own task, so that a change that
/// has started finishes even when the returned future is dropped.
///
/// # Errors
///
/// The error of `change`, or [`SessionError::Store`] when it panicked.
pub(crate) async fn detached<R, E>(
    change: impl Future<Output = Result<R, E>> + Send + 'static,
) -> Result<R, E>
where
    R: Send + 'static,
    E: From<SessionError> + Send + 'static,
{
    let joined = task::spawn(change).await;
    joined
        .map_err(io::Error::from)
        .map_err(SessionError::from)?
}
