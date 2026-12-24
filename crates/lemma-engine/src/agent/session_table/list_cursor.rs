use std::cmp::Reverse;
use std::collections::HashMap;

use futures::{Stream, stream};
use lemma_exec::tool::CancelToken;
use tokio::sync::watch;
use uuid::Uuid;

use super::{SessionRow, TableSnapshot};

/// What changed in the session list since the previous change a watcher received.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionListChange {
    /// True for the first change of a watcher, whose `rows` are the complete list.
    pub reset: bool,
    /// Created and changed sessions, most recently updated first.
    pub rows: Vec<SessionRow>,
    /// Sessions deleted since the previous change.
    pub deleted: Vec<Uuid>,
}

/// What one watcher of the list has received.
pub(super) struct ListCursor {
    table: watch::Receiver<TableSnapshot>,
    /// Revision of each session the watcher knows; `None` before its first change.
    seen: Option<HashMap<Uuid, u64>>,
    shutdown: CancelToken,
}

impl ListCursor {
    pub(super) fn new(table: watch::Receiver<TableSnapshot>, shutdown: CancelToken) -> Self {
        Self {
            table,
            seen: None,
            shutdown,
        }
    }

    pub(super) fn into_changes(
        self,
    ) -> impl Stream<Item = SessionListChange> + Send + 'static + use<> {
        stream::unfold(self, next_change)
    }

    /// What the watcher has not received, or `None` when that is nothing.
    fn advance(&mut self) -> Option<SessionListChange> {
        let table = self.table.borrow_and_update();
        let reset = self.seen.is_none();
        let seen = self.seen.get_or_insert_default();
        let mut rows = Vec::new();
        for (&id, entry) in &table.rows {
            if seen.insert(id, entry.revision) != Some(entry.revision) {
                rows.push(entry.row.clone());
            }
        }
        let mut deleted = Vec::new();
        if seen.len() > table.rows.len() {
            seen.retain(|id, _| {
                let is_listed = table.rows.contains_key(id);
                if !is_listed {
                    deleted.push(*id);
                }
                is_listed
            });
        }
        drop(table);
        rows.sort_unstable_by_key(|row| Reverse((row.session.updated_at, row.session.id)));
        (reset || !rows.is_empty() || !deleted.is_empty()).then_some(SessionListChange {
            reset,
            rows,
            deleted,
        })
    }
}

async fn next_change(mut cursor: ListCursor) -> Option<(SessionListChange, ListCursor)> {
    loop {
        if cursor.shutdown.is_cancelled() {
            return None;
        }
        if let Some(change) = cursor.advance() {
            return Some((change, cursor));
        }
        tokio::select! {
            biased;
            () = cursor.shutdown.cancelled() => return None,
            changed = cursor.table.changed() => changed.ok()?,
        }
    }
}
