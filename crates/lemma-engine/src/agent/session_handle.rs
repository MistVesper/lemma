mod close_open_turn;

use std::sync::Arc;

use chrono::Utc;
use lemma_store::session::{
    Message as StoredMessage, Session, SessionEntry, SessionError, SessionLogWriter, SessionService,
};
use tokio::sync::{Mutex, MutexGuard};
use uuid::Uuid;

use crate::agent::branch_target::BranchTarget;
use crate::agent::loaded_tree::LoadedTree;
use crate::agent::persist;
use crate::agent::session_event::TurnOutcome;
use crate::agent::session_log;
use crate::agent::session_slot::SessionSlot;
use crate::agent::session_tree::SessionTree;
use crate::agent::slot_state::QueuedTurn;
use crate::agent::turn_closure::TurnClosure;

/// One session's tree lock contents.
#[derive(Debug, Default)]
pub(crate) struct HandleTreeState {
    pub(crate) deleted: bool,
    pub(crate) loaded: Option<LoadedSession>,
}

/// A session read from its log: the replayed tree and the writer that appends to it.
#[derive(Debug)]
pub(crate) struct LoadedSession {
    pub(crate) tree: LoadedTree,
    pub(crate) log: SessionLogWriter,
}

/// Single writer of one session: every append to `<id>.jsonl` holds the tree lock
/// through [`lock_tree`](Self::lock_tree) and goes through [`session_log::append`].
#[derive(Debug)]
pub(crate) struct SessionHandle<A> {
    pub(crate) session_id: Uuid,
    pub(crate) slot: SessionSlot<A>,
    tree_lock: Mutex<HandleTreeState>,
}

impl<A> SessionHandle<A> {
    pub(crate) fn new(session_id: Uuid, last_outcome: Option<TurnOutcome>) -> Self {
        Self {
            session_id,
            slot: SessionSlot::new(last_outcome),
            tree_lock: Mutex::default(),
        }
    }

    pub(crate) async fn lock_tree(&self) -> MutexGuard<'_, HandleTreeState> {
        self.tree_lock.lock().await
    }

    pub(crate) async fn ensure_loaded<'guard>(
        &self,
        state: &'guard mut HandleTreeState,
        sessions: &SessionService,
    ) -> Result<&'guard mut LoadedSession, SessionError> {
        if state.deleted {
            return Err(SessionError::NotFound);
        }
        let loaded = match state.loaded.take() {
            Some(loaded) => loaded,
            None => {
                if sessions.find(self.session_id).is_none() {
                    return Err(SessionError::NotFound);
                }
                let (parsed, log) =
                    SessionLogWriter::load(sessions.log_path(self.session_id)).await?;
                let mut loaded = LoadedSession {
                    tree: LoadedTree::from_session(parsed.session(), parsed.messages),
                    log,
                };
                if !self.slot.is_running() {
                    self.close_open_turn_parts(
                        &mut loaded,
                        sessions,
                        None,
                        false,
                        &TurnClosure::interrupted(),
                    )
                    .await?;
                }
                loaded
            }
        };
        Ok(state.loaded.insert(loaded))
    }

    /// Closes a turn an earlier run left open, then appends `turn`'s user message at `target`.
    pub(crate) async fn start_turn(
        &self,
        state: &mut HandleTreeState,
        sessions: &SessionService,
        target: BranchTarget,
        turn: &QueuedTurn<A>,
    ) -> Result<Arc<StoredMessage>, SessionError> {
        let loaded = self.ensure_loaded(state, sessions).await?;
        self.close_open_turn_parts(loaded, sessions, None, false, &TurnClosure::interrupted())
            .await?;
        let parent_id = loaded.tree.resolve_branch_parent(target)?;
        let id = turn.user_message_id;
        let entry = persist::user(id, self.session_id, parent_id, turn.content.clone());
        let record = SessionEntry::from(&entry);
        session_log::append(loaded, sessions, &[record], |tree| tree.push_message(entry)).await
    }

    pub(crate) async fn append_settled(
        &self,
        sessions: &SessionService,
        entry: StoredMessage,
    ) -> Result<Arc<StoredMessage>, SessionError> {
        let mut state = self.lock_tree().await;
        let loaded = self.ensure_loaded(&mut state, sessions).await?;
        let record = SessionEntry::from(&entry);
        session_log::append(loaded, sessions, &[record], |tree| tree.push_message(entry)).await
    }

    pub(crate) async fn list_messages(
        &self,
        sessions: &SessionService,
    ) -> Result<SessionTree, SessionError> {
        let mut state = self.lock_tree().await;
        let tree = &self.ensure_loaded(&mut state, sessions).await?.tree;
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
        let mut state = self.lock_tree().await;
        if self.slot.is_running() {
            return Ok(None);
        }
        let loaded = self.ensure_loaded(&mut state, sessions).await?;
        if let Some(target_id) = leaf_id {
            loaded.tree.validate_turn_boundary(target_id)?;
        }
        let now = Utc::now();
        let record = SessionEntry::Leaf {
            leaf_id,
            updated_at: now,
        };
        session_log::append(loaded, sessions, &[record], |tree| {
            tree.apply_leaf(leaf_id, now);
        })
        .await?;
        Ok(Some(loaded.tree.meta.clone()))
    }

    pub(crate) async fn set_message_label(
        &self,
        sessions: &SessionService,
        message_id: Uuid,
        label: &str,
    ) -> Result<StoredMessage, SessionError> {
        let mut state = self.lock_tree().await;
        let loaded = self.ensure_loaded(&mut state, sessions).await?;
        let Some(&index) = loaded.tree.index_by_id.get(&message_id) else {
            return Err(SessionError::MessageNotFound);
        };
        let trimmed = label.trim();
        let label = (!trimmed.is_empty()).then(|| trimmed.to_owned());
        let now = Utc::now();
        let record = SessionEntry::Label {
            target_id: message_id,
            label: label.clone(),
            created_at: now,
        };
        let labeled = session_log::append(loaded, sessions, &[record], |tree| {
            tree.apply_label(index, label, now)
        })
        .await?;
        Ok(StoredMessage::clone(&labeled))
    }

    pub(crate) async fn rename(
        &self,
        sessions: &SessionService,
        title: &str,
    ) -> Result<Session, SessionError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(SessionError::TitleRequired);
        }
        let mut state = self.lock_tree().await;
        let loaded = self.ensure_loaded(&mut state, sessions).await?;
        let now = Utc::now();
        let record = SessionEntry::SessionInfo {
            title: title.to_owned(),
            updated_at: now,
        };
        session_log::append(loaded, sessions, &[record], |tree| {
            tree.apply_rename(title.to_owned(), now);
        })
        .await?;
        Ok(loaded.tree.meta.clone())
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::sync::Arc;
    use std::{env, fs};

    use chrono::Utc;
    use lemma_core::{
        ApiFormat, ContentBlock, Failure, FailureReason, Message as CoreMessage, ModelCapabilities,
        ResolvedTurnPlan, StepParams, StopReason, ToolCall,
    };
    use lemma_exec::tool::CancelToken;
    use lemma_store::session::{
        Message as StoredMessage, MessageStatus, SessionError, SessionLogWriter, SessionService,
    };
    use serde_json::Map;
    use uuid::Uuid;

    use crate::agent::QueueDelivery;
    use crate::agent::branch_target::BranchTarget;
    use crate::agent::persist;
    use crate::agent::session_event::{SessionEventKind, TurnOutcome};
    use crate::agent::slot_state::QueuedTurn;
    use crate::agent::turn_closure::TurnClosure;

    use super::SessionHandle;

    fn user_msg(session_id: Uuid) -> StoredMessage {
        persist::user(Uuid::new_v4(), session_id, None, "hi".to_owned())
    }

    async fn tool_result_leaf(
        handle: &SessionHandle<()>,
        sessions: &SessionService,
        session_id: Uuid,
    ) -> Result<Arc<StoredMessage>, Box<dyn Error>> {
        let user = handle
            .append_settled(sessions, user_msg(session_id))
            .await?;
        let step = handle
            .append_settled(
                sessions,
                persist::settled(
                    Uuid::new_v4(),
                    session_id,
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
        Ok(handle
            .append_settled(
                sessions,
                persist::settled(
                    Uuid::new_v4(),
                    session_id,
                    Some(step.id),
                    CoreMessage::ToolResult {
                        tool_call_id: "c1".to_owned(),
                        tool_name: "bash".to_owned(),
                        content: Vec::new(),
                        is_error: false,
                        details: None,
                        started_at: None,
                        finished_at: None,
                    },
                ),
            )
            .await?)
    }

    #[tokio::test]
    async fn handle_guards_deleted_sessions_and_updates_loaded_rename() -> Result<(), Box<dyn Error>>
    {
        let dir = env::temp_dir().join(format!("lemma-handle-{}", Uuid::new_v4()));
        let sessions = SessionService::open(&dir).await?;
        let session = sessions.create(None).await?;
        let handle: SessionHandle<()> = SessionHandle::new(session.id, None);

        let unloaded_rename = handle.rename(&sessions, "Before Load").await?;
        assert_eq!(unloaded_rename.title, "Before Load");

        handle.slot.start_run(Uuid::new_v4(), CancelToken::new());
        let _ = handle.list_messages(&sessions).await?;
        assert!(handle.set_leaf(&sessions, None).await?.is_none());
        handle
            .slot
            .finish_with_terminal(SessionEventKind::TurnDone, TurnOutcome::Done, Utc::now());
        let _ = handle.list_messages(&sessions).await?;
        handle
            .close_open_turn(&sessions, None, false, &TurnClosure::Aborted)
            .await?;

        let user = handle
            .append_settled(&sessions, user_msg(session.id))
            .await?;
        handle
            .close_open_turn(&sessions, None, true, &TurnClosure::Aborted)
            .await?;

        let tool_assistant = handle
            .append_settled(
                &sessions,
                persist::settled(
                    Uuid::new_v4(),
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
        handle
            .close_open_turn(&sessions, None, false, &TurnClosure::Aborted)
            .await?;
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
            .set_message_label(&sessions, user.id, "  checkpoint  ")
            .await?;
        assert_eq!(labeled.label.as_deref(), Some("checkpoint"));
        let renamed = handle.rename(&sessions, " Loaded Title ").await?;
        assert_eq!(renamed.title, "Loaded Title");
        assert!(matches!(
            handle.rename(&sessions, "  ").await,
            Err(SessionError::TitleRequired)
        ));

        let (logged, _) = SessionLogWriter::load(sessions.log_path(session.id)).await?;
        assert_eq!(
            logged.session(),
            renamed,
            "the log replays the tree's metadata"
        );
        assert_eq!(
            sessions.find(session.id),
            Some(renamed),
            "the session list follows each append"
        );
        assert_eq!(
            logged.messages,
            handle.list_messages(&sessions).await?.messages
        );

        {
            let mut state = handle.lock_tree().await;
            state.deleted = true;
            assert!(matches!(
                handle.ensure_loaded(&mut state, &sessions).await,
                Err(SessionError::NotFound)
            ));
        }
        handle
            .close_open_turn(&sessions, None, false, &TurnClosure::Aborted)
            .await?;
        assert!(matches!(
            handle.rename(&sessions, "After Delete").await,
            Err(SessionError::NotFound)
        ));
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[tokio::test]
    async fn a_turn_that_fails_to_close_is_closed_before_the_next_turn()
    -> Result<(), Box<dyn Error>> {
        let dir = env::temp_dir().join(format!("lemma-handle-{}", Uuid::new_v4()));
        let sessions = SessionService::open(&dir).await?;
        let session = sessions.create(None).await?;
        let log_path = sessions.log_path(session.id);
        let handle: SessionHandle<()> = SessionHandle::new(session.id, None);
        handle.slot.start_run(Uuid::new_v4(), CancelToken::new());
        let user = handle
            .append_settled(&sessions, user_msg(session.id))
            .await?;

        let writable = fs::metadata(&log_path)?.permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        fs::set_permissions(&log_path, read_only)?;
        handle
            .close_failed_turn(
                &sessions,
                (Uuid::new_v4(), "m", ApiFormat::Anthropic),
                &Failure::new(
                    FailureReason::Internal,
                    "store error: append failed".to_owned(),
                ),
            )
            .await;
        handle
            .slot
            .finish_with_terminal(SessionEventKind::TurnDone, TurnOutcome::Done, Utc::now());
        assert_eq!(
            handle.list_messages(&sessions).await?.leaf_id,
            Some(user.id),
            "a failed close leaves the turn open in memory and in the log"
        );
        assert_eq!(
            sessions.find(session.id).and_then(|listed| listed.leaf_id),
            Some(user.id),
            "a failed close leaves the session list unchanged"
        );
        let (logged, _) = SessionLogWriter::load(log_path.clone()).await?;
        assert_eq!(logged.messages.len(), 1);
        fs::set_permissions(&log_path, writable)?;

        let next_turn: QueuedTurn<()> = QueuedTurn {
            user_message_id: Uuid::new_v4(),
            content: "next".to_owned(),
            provider_id: Uuid::new_v4(),
            model: "m".to_owned(),
            delivery: QueueDelivery::FollowUp,
            adapter: (),
            api_format: ApiFormat::Anthropic,
            context_window: 128_000,
            plan: Box::new(ResolvedTurnPlan {
                tool_calling: false,
                thinking_enabled: false,
                local_web_search: false,
                local_web_fetch: false,
                capabilities: ModelCapabilities::default(),
                step_params: StepParams::default(),
            }),
        };
        let started = {
            let mut state = handle.lock_tree().await;
            handle
                .start_turn(&mut state, &sessions, BranchTarget::ActiveLeaf, &next_turn)
                .await?
        };
        let logged = SessionLogWriter::load(log_path).await?.0.messages;
        assert_eq!(
            logged.len(),
            3,
            "user, closing reply, and the next user message: {logged:?}"
        );
        let closing = &logged[1];
        assert_eq!(closing.status, MessageStatus::Error);
        assert_eq!(
            closing.failure,
            Some(Failure::new(
                FailureReason::ReplyInterrupted,
                "the engine stopped before the turn finished".to_owned()
            )),
            "an interrupted turn is closed as an interrupted reply"
        );
        assert_eq!(closing.parent_id, Some(user.id));
        assert_eq!(
            started.parent_id,
            Some(closing.id),
            "the next turn continues after the closed turn"
        );
        assert_eq!(*started, logged[2], "the next user message is logged");
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[tokio::test]
    async fn a_failed_turn_after_a_tool_result_still_records_its_failure()
    -> Result<(), Box<dyn Error>> {
        let dir = env::temp_dir().join(format!("lemma-handle-{}", Uuid::new_v4()));
        let sessions = SessionService::open(&dir).await?;
        let session = sessions.create(None).await?;
        let handle: SessionHandle<()> = SessionHandle::new(session.id, None);
        handle.slot.start_run(Uuid::new_v4(), CancelToken::new());
        let user = handle
            .append_settled(&sessions, user_msg(session.id))
            .await?;
        let step = handle
            .append_settled(
                &sessions,
                persist::settled(
                    Uuid::new_v4(),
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
        let result = handle
            .append_settled(
                &sessions,
                persist::settled(
                    Uuid::new_v4(),
                    session.id,
                    Some(step.id),
                    CoreMessage::ToolResult {
                        tool_call_id: "c1".to_owned(),
                        tool_name: "bash".to_owned(),
                        content: Vec::new(),
                        is_error: false,
                        details: None,
                        started_at: None,
                        finished_at: None,
                    },
                ),
            )
            .await?;

        let failure = Failure::new(FailureReason::Internal, "store error: disk full".to_owned());
        handle
            .close_failed_turn(
                &sessions,
                (Uuid::new_v4(), "m", ApiFormat::Anthropic),
                &failure,
            )
            .await;

        let (parsed, _) = SessionLogWriter::load(sessions.log_path(session.id)).await?;
        let logged = parsed.messages;
        assert_eq!(
            logged.len(),
            4,
            "the failed reply follows the tool result: {logged:?}"
        );
        let failed = &logged[3];
        assert_eq!(failed.parent_id, Some(result.id), "{failed:?}");
        assert_eq!(failed.status, MessageStatus::Error, "{failed:?}");
        assert_eq!(failed.failure, Some(failure), "{failed:?}");
        assert!(failed.body.content().is_empty(), "{failed:?}");
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[tokio::test]
    async fn an_interrupted_turn_at_a_tool_result_is_closed_on_load() -> Result<(), Box<dyn Error>>
    {
        let dir = env::temp_dir().join(format!("lemma-handle-{}", Uuid::new_v4()));
        let sessions = SessionService::open(&dir).await?;
        let session = sessions.create(None).await?;
        let handle: SessionHandle<()> = SessionHandle::new(session.id, None);
        let result = tool_result_leaf(&handle, &sessions, session.id).await?;
        drop(handle);

        let reloaded: SessionHandle<()> = SessionHandle::new(session.id, None);
        let messages = reloaded.list_messages(&sessions).await?.messages;

        assert_eq!(
            messages.len(),
            4,
            "the open turn owes a reply: {messages:?}"
        );
        let closing = &messages[3];
        assert_eq!(closing.parent_id, Some(result.id), "{closing:?}");
        assert_eq!(closing.status, MessageStatus::Error, "{closing:?}");
        assert_eq!(
            closing.failure,
            Some(Failure::new(
                FailureReason::ReplyInterrupted,
                "the engine stopped before the turn finished".to_owned()
            )),
            "loading an interrupted turn closes it as an interrupted reply: {closing:?}"
        );
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[tokio::test]
    async fn an_aborted_turn_after_tool_results_stays_closed_on_load() -> Result<(), Box<dyn Error>>
    {
        let dir = env::temp_dir().join(format!("lemma-handle-{}", Uuid::new_v4()));
        let sessions = SessionService::open(&dir).await?;
        let session = sessions.create(None).await?;
        let handle: SessionHandle<()> = SessionHandle::new(session.id, None);
        tool_result_leaf(&handle, &sessions, session.id).await?;
        handle
            .close_open_turn(
                &sessions,
                Some((Uuid::new_v4(), "m", ApiFormat::Anthropic)),
                true,
                &TurnClosure::Aborted,
            )
            .await?;
        drop(handle);

        let reloaded: SessionHandle<()> = SessionHandle::new(session.id, None);
        let messages = reloaded.list_messages(&sessions).await?.messages;

        assert_eq!(messages.len(), 4, "the abort closes the turn: {messages:?}");
        let aborted = &messages[3];
        assert_eq!(aborted.status, MessageStatus::Aborted, "{aborted:?}");
        assert_eq!(aborted.failure, None, "{aborted:?}");
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
