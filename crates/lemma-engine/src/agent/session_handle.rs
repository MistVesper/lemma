use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use chrono::Utc;
use lemma_core::ApiFormat;
use lemma_store::session::{
    Message as StoredMessage, Session, SessionEntry, SessionError, SessionService, SessionTree,
    UnclosedTurnAction, append_entry_to_file, open_append_log, read_parsed_log,
};
use tokio::fs::File;
use tokio::sync::Mutex;
use uuid::Uuid;

use crate::agent::loaded_tree::LoadedTree;
use crate::agent::persist;
use crate::agent::session_event::SessionEventKind;
use crate::agent::session_slot::SessionSlot;

#[derive(Debug, Default)]
pub(crate) struct HandleTreeState {
    pub(crate) deleted: bool,
    pub(crate) tree: Option<LoadedTree>,
    pub(crate) log: Option<File>,
}

#[derive(Debug)]
pub(crate) struct SessionHandle<A> {
    pub(crate) session_id: Uuid,
    pub(crate) slot: Arc<SessionSlot<A>>,
    pub(crate) tree_lock: Mutex<HandleTreeState>,
    last_touched: AtomicU64,
}

impl<A> SessionHandle<A> {
    pub(crate) fn new(session_id: Uuid, touch: u64) -> Self {
        Self {
            session_id,
            slot: Arc::new(SessionSlot::default()),
            tree_lock: Mutex::new(HandleTreeState::default()),
            last_touched: AtomicU64::new(touch),
        }
    }

    pub(crate) fn touch(&self, tick: u64) {
        self.last_touched.store(tick, Ordering::Relaxed);
    }

    pub(crate) fn last_touched(&self) -> u64 {
        self.last_touched.load(Ordering::Relaxed)
    }

    pub(crate) fn approx_bytes(&self) -> usize {
        self.tree_lock
            .try_lock()
            .ok()
            .and_then(|g| g.tree.as_ref().map(|t| t.approx_bytes))
            .unwrap_or(0)
    }

    pub(crate) fn try_evict_idle(&self) -> usize {
        if self.slot.is_running() || self.slot.watcher_count() > 0 {
            return 0;
        }
        let Ok(mut guard) = self.tree_lock.try_lock() else {
            return 0;
        };
        if guard.deleted || self.slot.is_running() || self.slot.watcher_count() > 0 {
            return 0;
        }
        let freed = guard.tree.as_ref().map_or(0, |t| t.approx_bytes);
        guard.tree = None;
        guard.log = None;
        freed
    }

    pub(crate) async fn ensure_loaded<'guard>(
        &self,
        state: &'guard mut HandleTreeState,
        sessions: &SessionService,
    ) -> Result<&'guard mut LoadedTree, SessionError> {
        if state.deleted {
            return Err(SessionError::NotFound);
        }
        if state.tree.is_none() {
            let meta = sessions
                .find(self.session_id)
                .await?
                .ok_or(SessionError::NotFound)?;
            let parsed = read_parsed_log(&sessions.log_path(self.session_id)).await?;
            state.tree = Some(LoadedTree::from_session(meta, parsed.messages));
            if !self.slot.is_running() {
                self.close_open_turn_locked(state, sessions, None, false)
                    .await?;
            }
        }
        state
            .tree
            .as_mut()
            .ok_or_else(|| SessionError::Store("loaded tree missing".to_owned()))
    }

    pub(crate) async fn append_settled(
        &self,
        sessions: &SessionService,
        entry: StoredMessage,
    ) -> Result<Arc<StoredMessage>, SessionError> {
        let mut state = self.tree_lock.lock().await;
        self.ensure_loaded(&mut state, sessions).await?;
        self.append_settled_locked(&mut state, sessions, entry)
            .await
    }

    pub(crate) async fn append_settled_locked(
        &self,
        state: &mut HandleTreeState,
        sessions: &SessionService,
        entry: StoredMessage,
    ) -> Result<Arc<StoredMessage>, SessionError> {
        if state.deleted {
            return Err(SessionError::NotFound);
        }
        let record = SessionEntry::Message {
            id: entry.id,
            parent_id: entry.parent_id,
            body: Box::new(entry.body.clone()),
            status: entry.status,
            error: entry.error.clone(),
            provider_id: entry.provider_id,
            model: entry.model.clone(),
            api_format: entry.api_format.map(|f| f.as_str().to_owned()),
            created_at: entry.created_at,
        };
        let (file_size, mtime_ns) = self.write_record(state, sessions, &record).await?;
        sessions
            .record_log_append(
                self.session_id,
                Some(entry.id),
                entry.created_at,
                file_size,
                mtime_ns,
            )
            .await?;
        let tree = state
            .tree
            .as_mut()
            .ok_or_else(|| SessionError::Store("loaded tree missing".to_owned()))?;
        Ok(tree.push_message(entry))
    }

    pub(crate) async fn close_open_turn(
        &self,
        sessions: &SessionService,
        turn_meta: Option<(Uuid, &str, ApiFormat)>,
        emit_events: bool,
    ) -> Result<(), SessionError> {
        let mut state = self.tree_lock.lock().await;
        if state.deleted {
            return Ok(());
        }
        self.ensure_loaded(&mut state, sessions).await?;
        self.close_open_turn_locked(&mut state, sessions, turn_meta, emit_events)
            .await
    }

    async fn close_open_turn_locked(
        &self,
        state: &mut HandleTreeState,
        sessions: &SessionService,
        turn_meta: Option<(Uuid, &str, ApiFormat)>,
        emit_events: bool,
    ) -> Result<(), SessionError> {
        let (actions, mut current_leaf) = match &state.tree {
            Some(tree) => (tree.unclosed_actions(), tree.meta.leaf_id),
            None => return Ok(()),
        };
        for action in actions {
            let now = Utc::now();
            let entry = match action {
                UnclosedTurnAction::AbortedAssistant { parent_id } => {
                    persist::aborted_assistant(self.session_id, parent_id, turn_meta, now)
                }
                UnclosedTurnAction::CancelledToolResult {
                    tool_call_id,
                    tool_name,
                } => {
                    let Some(parent_id) = current_leaf else {
                        continue;
                    };
                    persist::cancelled_tool_result(
                        self.session_id,
                        parent_id,
                        tool_call_id,
                        tool_name,
                        now,
                    )
                }
            };
            let settled = self.append_settled_locked(state, sessions, entry).await?;
            current_leaf = Some(settled.id);
            if emit_events {
                self.slot.emit_at(
                    settled.created_at,
                    SessionEventKind::MessageSettled { message: settled },
                );
            }
        }
        Ok(())
    }

    pub(crate) async fn list_messages(
        &self,
        sessions: &SessionService,
    ) -> Result<SessionTree, SessionError> {
        let mut state = self.tree_lock.lock().await;
        let tree = self.ensure_loaded(&mut state, sessions).await?;
        Ok(SessionTree {
            leaf_id: tree.meta.leaf_id,
            messages: tree.messages.iter().map(|m| (**m).clone()).collect(),
        })
    }

    pub(crate) async fn set_leaf(
        &self,
        sessions: &SessionService,
        leaf_id: Option<Uuid>,
    ) -> Result<Option<Session>, SessionError> {
        let mut state = self.tree_lock.lock().await;
        if self.slot.is_running() {
            return Ok(None);
        }
        let tree = self.ensure_loaded(&mut state, sessions).await?;
        if let Some(target_id) = leaf_id {
            tree.validate_turn_boundary(target_id)?;
        }
        state.log = None;
        let updated = sessions.set_leaf(self.session_id, leaf_id).await?;
        if let Some(t) = &mut state.tree {
            t.apply_leaf(updated.leaf_id, updated.updated_at);
        }
        Ok(Some(updated))
    }

    pub(crate) async fn set_message_label(
        &self,
        sessions: &SessionService,
        message_id: Uuid,
        label: &str,
    ) -> Result<StoredMessage, SessionError> {
        let mut state = self.tree_lock.lock().await;
        if !self
            .ensure_loaded(&mut state, sessions)
            .await?
            .index_by_id
            .contains_key(&message_id)
        {
            return Err(SessionError::MessageNotFound);
        }
        state.log = None;
        let updated = sessions
            .set_message_label(self.session_id, message_id, label)
            .await?;
        if let Some(t) = &mut state.tree {
            let _ = t.apply_label(message_id, updated.label.clone(), Utc::now());
        }
        Ok(updated)
    }

    pub(crate) async fn rename(
        &self,
        sessions: &SessionService,
        title: &str,
    ) -> Result<Session, SessionError> {
        let mut state = self.tree_lock.lock().await;
        if state.deleted {
            return Err(SessionError::NotFound);
        }
        state.log = None;
        let updated = sessions.rename(self.session_id, title).await?;
        if let Some(t) = &mut state.tree {
            t.apply_rename(updated.title.clone(), updated.updated_at);
        }
        Ok(updated)
    }

    async fn write_record(
        &self,
        state: &mut HandleTreeState,
        sessions: &SessionService,
        record: &SessionEntry,
    ) -> Result<(i64, i64), SessionError> {
        if state.log.is_none() {
            state.log = Some(open_append_log(&sessions.log_path(self.session_id)).await?);
        }
        let Some(file) = state.log.as_mut() else {
            return Err(SessionError::Store("append log unavailable".to_owned()));
        };
        append_entry_to_file(file, record).await
    }
}
