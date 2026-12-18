use lemma_store::session::{
    SessionEntry, SessionError, SessionService, append_entry_to_file, open_append_log,
};
use tokio::fs::File;

use crate::agent::loaded_tree::LoadedTree;

/// Appends `record` to the session's `.jsonl` log through `log`, opening it on
/// first use, applies it to `tree` with `apply`, then records the new log stamp
/// in `session_index`.
///
/// A failed append leaves `tree` unchanged, so the loaded tree always matches the
/// log, and closes `log` so the next append reopens it with
/// [`open_append_log`], which truncates any torn tail the failed write left. A
/// failed index update is logged and left for startup `sync_index` to repair.
///
/// # Errors
///
/// [`SessionError::Store`] when opening or appending to the log fails.
pub(crate) async fn append<R>(
    log: &mut Option<File>,
    sessions: &SessionService,
    tree: &mut LoadedTree,
    record: &SessionEntry,
    apply: impl FnOnce(&mut LoadedTree) -> R,
) -> Result<R, SessionError> {
    let file = match log {
        Some(file) => file,
        None => log.insert(open_append_log(&sessions.log_path(tree.meta.id)).await?),
    };
    let (file_size, mtime_ns) = match append_entry_to_file(file, record).await {
        Ok(stamp) => stamp,
        Err(err) => {
            *log = None;
            return Err(err);
        }
    };
    let applied = apply(tree);
    if let Err(err) = sessions
        .record_log_append(&tree.meta, file_size, mtime_ns)
        .await
    {
        tracing::warn!(session_id = %tree.meta.id, error = %err, "session index update failed");
    }
    Ok(applied)
}
