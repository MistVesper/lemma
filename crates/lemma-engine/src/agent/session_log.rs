use lemma_store::session::{
    SessionEntry, SessionError, SessionService, append_entries_to_file, open_append_log,
};
use tokio::fs::File;

use crate::agent::loaded_tree::LoadedTree;

/// Appends `records` as one batch to the session's `.jsonl` log through `log`, opening
/// it on first use, applies them to `tree` with `apply`, then lists the updated session.
///
/// A failed append leaves `tree` and the session list unchanged and closes `log`, so the
/// next append reopens it with [`open_append_log`], which truncates any torn tail the
/// failed write left.
///
/// # Errors
///
/// [`SessionError::Store`] when opening or appending to the log fails.
pub(crate) async fn append<R>(
    log: &mut Option<File>,
    sessions: &SessionService,
    tree: &mut LoadedTree,
    records: &[SessionEntry],
    apply: impl FnOnce(&mut LoadedTree) -> R,
) -> Result<R, SessionError> {
    let file = match log {
        Some(file) => file,
        None => log.insert(open_append_log(&sessions.log_path(tree.meta.id)).await?),
    };
    if let Err(err) = append_entries_to_file(file, records).await {
        *log = None;
        return Err(err);
    }
    let applied = apply(tree);
    sessions.record_append(&tree.meta);
    Ok(applied)
}
