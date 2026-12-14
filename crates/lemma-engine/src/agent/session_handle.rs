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
        self.ensure_loaded_parts(state, sessions)
            .await
            .map(|(tree, _)| tree)
    }

    async fn ensure_loaded_parts<'guard>(
        &self,
        state: &'guard mut HandleTreeState,
        sessions: &SessionService,
    ) -> Result<(&'guard mut LoadedTree, &'guard mut Option<File>), SessionError> {
        if state.deleted {
            return Err(SessionError::NotFound);
        }
        let tree = match state.tree.take() {
            Some(tree) => tree,
            None => {
                let meta = sessions
                    .find(self.session_id)
                    .await?
                    .ok_or(SessionError::NotFound)?;
                let parsed = read_parsed_log(&sessions.log_path(self.session_id)).await?;
                let mut loaded = LoadedTree::from_session(meta, parsed.messages);
                if !self.slot.is_running() {
                    self.close_open_turn_parts(&mut loaded, &mut state.log, sessions, None, false)
                        .await?;
                }
                loaded
            }
        };
        Ok((state.tree.insert(tree), &mut state.log))
    }

    pub(crate) async fn append_settled(
        &self,
        sessions: &SessionService,
        entry: StoredMessage,
    ) -> Result<Arc<StoredMessage>, SessionError> {
        let mut state = self.tree_lock.lock().await;
        let (tree, log) = self.ensure_loaded_parts(&mut state, sessions).await?;
        self.append_settled_parts(tree, log, sessions, entry).await
    }

    async fn append_settled_parts(
        &self,
        tree: &mut LoadedTree,
        log: &mut Option<File>,
        sessions: &SessionService,
        entry: StoredMessage,
    ) -> Result<Arc<StoredMessage>, SessionError> {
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
        let (file_size, mtime_ns) = self.write_record(log, sessions, &record).await?;
        sessions
            .record_log_append(
                self.session_id,
                Some(entry.id),
                entry.created_at,
                file_size,
                mtime_ns,
            )
            .await?;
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
        let (tree, log) = self.ensure_loaded_parts(&mut state, sessions).await?;
        self.close_open_turn_parts(tree, log, sessions, turn_meta, emit_events)
            .await
    }

    async fn close_open_turn_parts(
        &self,
        tree: &mut LoadedTree,
        log: &mut Option<File>,
        sessions: &SessionService,
        turn_meta: Option<(Uuid, &str, ApiFormat)>,
        emit_events: bool,
    ) -> Result<(), SessionError> {
        let Some(mut current_leaf) = tree.meta.leaf_id else {
            return Ok(());
        };
        let actions = tree.unclosed_actions();
        for action in actions {
            let now = Utc::now();
            let entry = match action {
                UnclosedTurnAction::AbortedAssistant { parent_id } => {
                    persist::aborted_assistant(self.session_id, parent_id, turn_meta, now)
                }
                UnclosedTurnAction::CancelledToolResult {
                    tool_call_id,
                    tool_name,
                } => persist::cancelled_tool_result(
                    self.session_id,
                    current_leaf,
                    tool_call_id,
                    tool_name,
                    now,
                ),
            };
            let settled = self
                .append_settled_parts(tree, log, sessions, entry)
                .await?;
            current_leaf = settled.id;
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
        let (tree, log) = self.ensure_loaded_parts(&mut state, sessions).await?;
        if let Some(target_id) = leaf_id {
            tree.validate_turn_boundary(target_id)?;
        }
        *log = None;
        let updated = sessions.set_leaf(self.session_id, leaf_id).await?;
        tree.apply_leaf(updated.leaf_id, updated.updated_at);
        Ok(Some(updated))
    }

    pub(crate) async fn set_message_label(
        &self,
        sessions: &SessionService,
        message_id: Uuid,
        label: &str,
    ) -> Result<StoredMessage, SessionError> {
        let mut state = self.tree_lock.lock().await;
        let (tree, log) = self.ensure_loaded_parts(&mut state, sessions).await?;
        if !tree.index_by_id.contains_key(&message_id) {
            return Err(SessionError::MessageNotFound);
        }
        *log = None;
        let updated = sessions
            .set_message_label(self.session_id, message_id, label)
            .await?;
        let _ = tree.apply_label(message_id, updated.label.clone(), Utc::now());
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
        log: &mut Option<File>,
        sessions: &SessionService,
        record: &SessionEntry,
    ) -> Result<(i64, i64), SessionError> {
        let file = match log {
            Some(file) => file,
            None => log.insert(open_append_log(&sessions.log_path(self.session_id)).await?),
        };
        append_entry_to_file(file, record).await
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::{env, fs};

    use chrono::Utc;
    use lemma_core::{ContentBlock, Message as CoreMessage, StopReason, TextContent, ToolCall};
    use lemma_exec::tool::CancelToken;
    use lemma_store::db;
    use lemma_store::session::{
        Message as StoredMessage, MessageStatus, SessionError, SessionService,
    };
    use serde_json::Map;
    use uuid::Uuid;

    use crate::agent::session_event::{SessionEventKind, TurnOutcome};

    use super::SessionHandle;

    fn stored_msg(session_id: Uuid, parent_id: Option<Uuid>, body: CoreMessage) -> StoredMessage {
        StoredMessage {
            id: Uuid::new_v4(),
            session_id,
            parent_id,
            body,
            status: MessageStatus::Done,
            error: None,
            provider_id: None,
            model: None,
            api_format: None,
            label: None,
            created_at: Utc::now(),
        }
    }

    #[tokio::test]
    async fn handle_guards_deleted_and_locked_eviction_and_updates_loaded_rename()
    -> Result<(), Box<dyn Error>> {
        let dir = env::temp_dir().join(format!("lemma-handle-{}", Uuid::new_v4()));
        let sessions = SessionService::new(db::in_memory().await?, &dir);
        let session = sessions.create(None).await?;
        let handle: SessionHandle<()> = SessionHandle::new(session.id, 1);

        let unloaded_rename = handle.rename(&sessions, "Before Load").await?;
        assert_eq!(unloaded_rename.title, "Before Load");

        handle.slot.start_run(Uuid::new_v4(), CancelToken::new());
        let _ = handle.list_messages(&sessions).await?;
        assert!(handle.set_leaf(&sessions, None).await?.is_none());
        assert_eq!(handle.try_evict_idle(), 0, "running handle skips eviction");
        let _ = handle.slot.finish_with_terminal(
            SessionEventKind::TurnDone,
            TurnOutcome::Done,
            Utc::now(),
        );
        assert!(handle.try_evict_idle() > 0, "idle handle evicts tree");

        let _ = handle.list_messages(&sessions).await?;
        let _ = handle.list_messages(&sessions).await?;
        handle.close_open_turn(&sessions, None, false).await?;

        let user = handle
            .append_settled(
                &sessions,
                stored_msg(
                    session.id,
                    None,
                    CoreMessage::User {
                        content: vec![ContentBlock::Text(TextContent {
                            text: "hi".to_owned(),
                        })],
                    },
                ),
            )
            .await?;
        handle.close_open_turn(&sessions, None, true).await?;

        let tool_assistant = handle
            .append_settled(
                &sessions,
                stored_msg(
                    session.id,
                    Some(user.id),
                    CoreMessage::Assistant {
                        content: vec![ContentBlock::ToolCall(ToolCall::new(
                            "c1",
                            "bash",
                            Map::new(),
                        ))],
                        stop_reason: StopReason::ToolUse,
                        usage: None,
                    },
                ),
            )
            .await?;
        handle.close_open_turn(&sessions, None, false).await?;
        let tree_after_close = handle.list_messages(&sessions).await?;
        let closed_leaf = tree_after_close.leaf_id.ok_or("missing closed leaf")?;
        assert!(
            handle
                .set_leaf(&sessions, Some(tool_assistant.id))
                .await
                .is_err()
        );
        assert!(
            handle
                .set_leaf(&sessions, Some(closed_leaf))
                .await?
                .is_some()
        );
        assert!(handle.set_leaf(&sessions, None).await?.is_some());

        assert!(matches!(
            handle
                .set_message_label(&sessions, Uuid::new_v4(), "missing")
                .await,
            Err(SessionError::MessageNotFound)
        ));
        let labeled = handle
            .set_message_label(&sessions, user.id, "checkpoint")
            .await?;
        assert_eq!(labeled.label.as_deref(), Some("checkpoint"));

        let renamed = handle.rename(&sessions, "Loaded Title").await?;
        assert_eq!(renamed.title, "Loaded Title");

        {
            let mut state = handle.tree_lock.lock().await;
            assert_eq!(handle.try_evict_idle(), 0, "busy lock skips eviction");
            state.deleted = true;
            assert!(matches!(
                handle.ensure_loaded(&mut state, &sessions).await,
                Err(SessionError::NotFound)
            ));
        }
        assert_eq!(handle.try_evict_idle(), 0, "deleted handle skips eviction");
        handle.close_open_turn(&sessions, None, false).await?;
        assert!(matches!(
            handle.rename(&sessions, "After Delete").await,
            Err(SessionError::NotFound)
        ));
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
