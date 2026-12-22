use lemma_store::session::{SessionEntry, SessionError, SessionService};

use crate::agent::loaded_tree::LoadedTree;
use crate::agent::session_handle::LoadedSession;

/// Appends `records` as one batch to the session's `.jsonl` log, applies them to its tree
/// with `apply`, then lists the updated session.
///
/// A failed append leaves the tree and the session list unchanged.
///
/// # Errors
///
/// [`SessionError::Store`] when appending to the log fails.
pub(crate) async fn append<R>(
    loaded: &mut LoadedSession,
    sessions: &SessionService,
    records: &[SessionEntry],
    apply: impl FnOnce(&mut LoadedTree) -> R,
) -> Result<R, SessionError> {
    loaded.log.append(records).await?;
    let applied = apply(&mut loaded.tree);
    sessions.record_append(&loaded.tree.meta);
    Ok(applied)
}
