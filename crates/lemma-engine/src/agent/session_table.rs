use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

use futures::{Stream, stream};
use lemma_exec::tool::CancelToken;
use lemma_store::session::{Session, SessionService};
use tokio::sync::watch;
use uuid::Uuid;

use crate::agent::session_event::{EndedRun, TurnOutcome};

/// One client of the engine, which controls the sessions it changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ConnectionId(u64);

impl ConnectionId {
    /// The engine's own connection, used by direct calls; it never disconnects.
    pub const ENGINE: Self = Self(0);
}

/// A listed session with its draft, its runs, and who controls it.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionRow {
    /// The stored session.
    pub session: Session,
    /// Unsent composer text; empty when none is stored.
    pub draft: String,
    /// User message of the running turn; `None` when the session is idle.
    pub active_message_id: Option<Uuid>,
    /// Latest run that ended since startup; it stays while another one is active.
    pub last_run: Option<EndedRun>,
    /// The only connection that may change the session; any may take a session without one.
    pub controller: Option<ConnectionId>,
}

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

/// Every listed session as watchers of the session list see it.
///
/// No other lock is taken while the table is locked, so any lock may be held when calling it.
#[derive(Debug)]
pub(crate) struct SessionTable {
    table: watch::Sender<TableSnapshot>,
    last_connection: AtomicU64,
}

#[derive(Debug, Default)]
struct TableSnapshot {
    /// Grows with every changed row.
    revision: u64,
    rows: HashMap<Uuid, RevisedRow>,
    /// Open connections. Only these can control a session, so that a call that outlives its
    /// connection leaves the session free.
    connections: HashSet<ConnectionId>,
}

#[derive(Debug)]
struct RevisedRow {
    /// Revision of the table that last changed the row.
    revision: u64,
    row: SessionRow,
}

/// What one watcher of the list has received.
struct ListCursor {
    table: watch::Receiver<TableSnapshot>,
    /// Revision of each session the watcher knows; `None` before its first change.
    seen: Option<HashMap<Uuid, u64>>,
    shutdown: CancelToken,
}

impl SessionTable {
    /// Lists the stored sessions, each idle, free, and without a draft.
    pub(crate) fn new(sessions: &SessionService) -> Self {
        let mut table = TableSnapshot::default();
        table.connections.insert(ConnectionId::ENGINE);
        for session in sessions.list_sessions() {
            table.revise(&session);
        }
        Self {
            table: watch::Sender::new(table),
            last_connection: AtomicU64::new(ConnectionId::ENGINE.0),
        }
    }

    pub(crate) fn find(&self, session_id: Uuid) -> Option<SessionRow> {
        let table = self.table.borrow();
        table.rows.get(&session_id).map(|entry| entry.row.clone())
    }

    pub(crate) fn active_message_id(&self, session_id: Uuid) -> Option<Uuid> {
        let table = self.table.borrow();
        table.rows.get(&session_id)?.row.active_message_id
    }

    /// Whether `session_id` is running and, when it is idle, how its latest run ended.
    pub(crate) fn run_state(&self, session_id: Uuid) -> (bool, Option<TurnOutcome>) {
        let table = self.table.borrow();
        let Some(RevisedRow { row, .. }) = table.rows.get(&session_id) else {
            return (false, None);
        };
        if row.active_message_id.is_some() {
            return (true, None);
        }
        let outcome = row.last_run.as_ref().map(|run| run.outcome.clone());
        (false, outcome)
    }

    /// Lists the created `session` under the control of `creator`.
    pub(crate) fn insert(&self, session: &Session, creator: ConnectionId) {
        self.table.send_modify(|table| {
            let controller = table.connections.get(&creator).copied();
            table.revise(session).controller = controller;
        });
    }

    /// Replaces the stored part of the row of `session`, listing it when it is new.
    pub(crate) fn record(&self, session: &Session) {
        self.table.send_if_modified(|table| {
            let listed = table.rows.get(&session.id);
            if listed.is_some_and(|entry| entry.row.session == *session) {
                return false;
            }
            table.revise(session);
            true
        });
    }

    /// Records a change of the run of `session`: the message it now works on, and the run that
    /// ended with the change.
    pub(crate) fn record_run(
        &self,
        session: &Session,
        active_message_id: Option<Uuid>,
        ended: Option<EndedRun>,
    ) {
        self.table.send_if_modified(|table| {
            let is_same = |row: &SessionRow| {
                row.session == *session && row.active_message_id == active_message_id
            };
            let listed = table.rows.get(&session.id);
            if ended.is_none() && listed.is_some_and(|entry| is_same(&entry.row)) {
                return false;
            }
            let row = table.revise(session);
            row.active_message_id = active_message_id;
            if ended.is_some() {
                row.last_run = ended;
            }
            true
        });
    }

    pub(crate) fn set_draft(&self, session_id: Uuid, text: &str) {
        self.change(session_id, |row, _| {
            let is_new = row.draft != text;
            if is_new {
                text.clone_into(&mut row.draft);
            }
            is_new
        });
    }

    /// Unlists `session_id`, whose files are gone.
    pub(crate) fn remove(&self, session_id: Uuid) {
        self.table
            .send_if_modified(|table| table.rows.remove(&session_id).is_some());
    }

    pub(crate) fn connect(&self) -> ConnectionId {
        let connection = ConnectionId(self.last_connection.fetch_add(1, Ordering::Relaxed) + 1);
        self.table.send_if_modified(|table| {
            table.connections.insert(connection);
            false
        });
        connection
    }

    /// Frees every session `connection` controls and keeps its unfinished calls from
    /// controlling another one.
    pub(crate) fn disconnect(&self, connection: ConnectionId) {
        self.table.send_if_modified(|table| {
            table.connections.remove(&connection);
            let before = table.revision;
            for entry in table.rows.values_mut() {
                if entry.row.controller == Some(connection) {
                    entry.row.controller = None;
                    table.revision += 1;
                    entry.revision = table.revision;
                }
            }
            table.revision != before
        });
    }

    /// Gives `session_id` to `caller` when no connection controls it. Returns whether `caller`
    /// may change the session, which holds for an unlisted one too.
    pub(crate) fn claim(&self, session_id: Uuid, caller: ConnectionId) -> bool {
        let mut is_allowed = true;
        self.change(session_id, |row, connections| {
            is_allowed = row.controller.is_none_or(|controller| controller == caller);
            let is_claimed = row.controller.is_none() && connections.contains(&caller);
            if is_claimed {
                row.controller = Some(caller);
            }
            is_claimed
        });
        is_allowed
    }

    /// Gives `session_id` to `caller`, whoever controls it.
    pub(crate) fn take(&self, session_id: Uuid, caller: ConnectionId) {
        self.change(session_id, |row, connections| {
            let is_taken = row.controller != Some(caller) && connections.contains(&caller);
            if is_taken {
                row.controller = Some(caller);
            }
            is_taken
        });
    }

    /// Frees `session_id` when `caller` controls it.
    pub(crate) fn release(&self, session_id: Uuid, caller: ConnectionId) {
        self.change(session_id, |row, _| {
            row.controller
                .take_if(|controller| *controller == caller)
                .is_some()
        });
    }

    /// Streams the complete list, then what changed since the previous item, merged while the
    /// watcher is busy.
    pub(crate) fn subscribe(
        &self,
        shutdown: CancelToken,
    ) -> impl Stream<Item = SessionListChange> + Send + 'static + use<> {
        let cursor = ListCursor {
            table: self.table.subscribe(),
            seen: None,
            shutdown,
        };
        stream::unfold(cursor, next_change)
    }

    /// Publishes the row of `session_id` when `change`, which also gets the open connections,
    /// returns that it changed the row.
    fn change(
        &self,
        session_id: Uuid,
        change: impl FnOnce(&mut SessionRow, &HashSet<ConnectionId>) -> bool,
    ) {
        self.table.send_if_modified(|table| {
            let Some(entry) = table.rows.get_mut(&session_id) else {
                return false;
            };
            let is_changed = change(&mut entry.row, &table.connections);
            if is_changed {
                table.revision += 1;
                entry.revision = table.revision;
            }
            is_changed
        });
    }
}

impl TableSnapshot {
    /// The row of `session` with its stored part replaced, under a new revision.
    fn revise(&mut self, session: &Session) -> &mut SessionRow {
        self.revision += 1;
        let entry = self
            .rows
            .entry(session.id)
            .and_modify(|entry| entry.row.session.clone_from(session))
            .or_insert_with(|| RevisedRow {
                revision: 0,
                row: SessionRow {
                    session: session.clone(),
                    draft: String::new(),
                    active_message_id: None,
                    last_run: None,
                    controller: None,
                },
            });
        entry.revision = self.revision;
        &mut entry.row
    }
}

impl ListCursor {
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

#[cfg(test)]
mod tests {
    use std::env;
    use std::pin::Pin;

    use chrono::{DateTime, Utc};
    use futures::{FutureExt, StreamExt};
    use lemma_store::session::SessionError;

    use super::*;

    type Changes = Pin<Box<dyn Stream<Item = SessionListChange> + Send>>;

    async fn empty_table() -> Result<SessionTable, SessionError> {
        let sessions = SessionService::open(&env::temp_dir().join("lemma-no-such-dir")).await?;
        Ok(SessionTable::new(&sessions))
    }

    fn session(number: u128) -> Session {
        Session {
            id: Uuid::from_u128(number),
            title: String::new(),
            leaf_id: None,
            directory: None,
            updated_at: at(number),
        }
    }

    fn at(number: u128) -> DateTime<Utc> {
        DateTime::from_timestamp_nanos(i64::try_from(number).unwrap_or_default())
    }

    fn watch(table: &SessionTable) -> Changes {
        Box::pin(table.subscribe(CancelToken::new()))
    }

    /// The change that is ready, as its reset flag, changed ids, and deleted ids.
    fn ready(changes: &mut Changes) -> Option<(bool, Vec<u128>, Vec<u128>)> {
        let change = changes.next().now_or_never()??;
        let rows = change.rows.iter();
        Some((
            change.reset,
            rows.map(|row| row.session.id.as_u128()).collect(),
            change.deleted.iter().map(Uuid::as_u128).collect(),
        ))
    }

    fn controller(table: &SessionTable, session: &Session) -> Option<ConnectionId> {
        table.find(session.id)?.controller
    }

    #[tokio::test]
    async fn a_watcher_receives_the_whole_list_first_even_when_it_is_empty()
    -> Result<(), SessionError> {
        let table = empty_table().await?;
        let mut early = watch(&table);
        assert_eq!(ready(&mut early), Some((true, vec![], vec![])));
        assert_eq!(ready(&mut early), None, "nothing changed");

        table.record(&session(1));
        table.record(&session(2));

        assert_eq!(ready(&mut early), Some((false, vec![2, 1], vec![])));
        assert_eq!(ready(&mut watch(&table)), Some((true, vec![2, 1], vec![])));
        Ok(())
    }

    #[tokio::test]
    async fn a_watcher_that_falls_behind_loses_no_change_and_no_deletion()
    -> Result<(), SessionError> {
        let table = empty_table().await?;
        for number in 1..=600 {
            table.record(&session(number));
        }
        let mut slow = watch(&table);
        assert!(ready(&mut slow).is_some_and(|(reset, rows, _)| reset && rows.len() == 600));

        for round in 0..1_000 {
            table.set_draft(Uuid::from_u128(7), &round.to_string());
        }
        table.record_run(&session(8), Some(Uuid::from_u128(80)), None);
        for number in 10..=600 {
            table.remove(Uuid::from_u128(number));
        }
        table.record(&session(700));
        table.remove(Uuid::from_u128(700));

        let change = slow.next().now_or_never().flatten();
        let Some(change) = change else {
            panic!("the changes are ready");
        };
        let changed: Vec<_> = change
            .rows
            .iter()
            .map(|row| (row.session.id.as_u128(), row.draft.as_str()))
            .collect();
        assert_eq!(changed, [(8, ""), (7, "999")]);
        assert_eq!(
            change.deleted.len(),
            591,
            "one created meanwhile is unknown"
        );
        assert_eq!(ready(&mut slow), None);
        Ok(())
    }

    #[tokio::test]
    async fn writing_what_a_row_already_holds_wakes_no_watcher() -> Result<(), SessionError> {
        let table = empty_table().await?;
        table.record_run(&session(1), None, None);
        table.set_draft(Uuid::from_u128(1), "text");
        let mut changes = watch(&table);
        ready(&mut changes);

        table.record(&session(1));
        table.record_run(&session(1), None, None);
        table.set_draft(Uuid::from_u128(1), "text");
        table.set_draft(Uuid::from_u128(2), "unlisted");
        table.remove(Uuid::from_u128(2));
        table.release(Uuid::from_u128(1), ConnectionId::ENGINE);

        assert_eq!(ready(&mut changes), None);
        Ok(())
    }

    #[tokio::test]
    async fn the_latest_run_stays_listed_while_another_is_active() -> Result<(), SessionError> {
        let table = empty_table().await?;
        let (listed, message_id) = (session(1), Uuid::from_u128(10));
        let ended = EndedRun {
            outcome: TurnOutcome::Done,
            ended_at: at(5),
        };
        table.record_run(&listed, Some(message_id), None);
        assert_eq!(table.run_state(listed.id), (true, None));

        table.record_run(&listed, None, Some(ended.clone()));
        assert_eq!(table.run_state(listed.id), (false, Some(TurnOutcome::Done)));
        table.record_run(&listed, Some(message_id), None);

        assert_eq!(table.run_state(listed.id), (true, None));
        assert_eq!(
            table.find(listed.id).and_then(|row| row.last_run),
            Some(ended)
        );
        assert_eq!(table.run_state(Uuid::nil()), (false, None), "unlisted");
        Ok(())
    }

    #[tokio::test]
    async fn a_session_has_one_controller_until_it_is_taken_released_or_disconnected()
    -> Result<(), SessionError> {
        let table = empty_table().await?;
        let (first, second) = (table.connect(), table.connect());
        let (created, stored) = (session(1), session(2));
        table.insert(&created, first);
        table.record(&stored);
        assert_eq!(controller(&table, &created), Some(first));

        assert!(
            !table.claim(created.id, second),
            "the first one controls it"
        );
        assert!(table.claim(created.id, first));
        assert!(table.claim(stored.id, first), "a free session is claimed");
        assert_eq!(controller(&table, &stored), Some(first));

        table.take(created.id, second);
        assert!(!table.claim(created.id, first));
        table.release(created.id, first);
        assert_eq!(controller(&table, &created), Some(second), "not its own");
        table.release(created.id, second);
        assert_eq!(controller(&table, &created), None);

        let mut changes = watch(&table);
        ready(&mut changes);
        table.disconnect(first);
        assert_eq!(ready(&mut changes), Some((false, vec![2], vec![])));
        assert_eq!(controller(&table, &stored), None);
        Ok(())
    }

    #[tokio::test]
    async fn a_call_that_outlives_its_connection_controls_nothing() -> Result<(), SessionError> {
        let table = empty_table().await?;
        let gone = table.connect();
        table.disconnect(gone);

        table.insert(&session(1), gone);
        assert!(table.claim(Uuid::from_u128(1), gone), "the call may finish");
        table.take(Uuid::from_u128(1), gone);

        assert_eq!(controller(&table, &session(1)), None);
        Ok(())
    }

    #[tokio::test]
    async fn a_watch_of_the_list_ends_with_the_engine() -> Result<(), SessionError> {
        let table = empty_table().await?;
        let shutdown = CancelToken::new();
        let mut waiting = Box::pin(table.subscribe(shutdown.clone()));
        waiting.next().await;
        let mut dropped = watch(&table);
        dropped.next().await;

        shutdown.cancel_immediate();
        assert_eq!(waiting.next().await, None);
        assert_eq!(Box::pin(table.subscribe(shutdown)).next().await, None);

        drop(table);
        assert_eq!(dropped.next().await, None);
        Ok(())
    }
}
