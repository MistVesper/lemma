use chrono::Utc;
use lemma_core::ApiFormat;
use lemma_store::session::{SessionEntry, SessionError, SessionService};
use tokio::fs::File;
use uuid::Uuid;

use crate::agent::loaded_tree::{LoadedTree, UnclosedTurnAction};
use crate::agent::persist;
use crate::agent::session_event::SessionEventKind;
use crate::agent::session_log;
use crate::agent::turn_closure::TurnClosure;

use super::SessionHandle;

impl<A> SessionHandle<A> {
    pub(crate) async fn close_open_turn(
        &self,
        sessions: &SessionService,
        turn_meta: Option<(Uuid, &str, ApiFormat)>,
        emit_events: bool,
        closure: &TurnClosure,
    ) -> Result<(), SessionError> {
        let mut state = self.lock_tree().await;
        if state.deleted {
            return Ok(());
        }
        let (tree, log) = self.ensure_loaded(&mut state, sessions).await?;
        self.close_open_turn_parts(tree, log, sessions, turn_meta, emit_events, closure)
            .await
    }

    /// Closes the turn a failed run left open; when that fails too, the next
    /// [`start_turn`](SessionHandle::start_turn) or tree load closes it.
    pub(crate) async fn close_failed_turn(
        &self,
        sessions: &SessionService,
        turn_meta: (Uuid, &str, ApiFormat),
        error: &str,
    ) {
        let closure = TurnClosure::Failed {
            error: error.to_owned(),
        };
        if let Err(err) = self
            .close_open_turn(sessions, Some(turn_meta), true, &closure)
            .await
        {
            tracing::warn!(session_id = %self.session_id, error = %err, "failed turn left open");
        }
    }

    pub(super) async fn close_open_turn_parts(
        &self,
        tree: &mut LoadedTree,
        log: &mut Option<File>,
        sessions: &SessionService,
        turn_meta: Option<(Uuid, &str, ApiFormat)>,
        emit_events: bool,
        closure: &TurnClosure,
    ) -> Result<(), SessionError> {
        let Some(mut current_leaf) = tree.meta.leaf_id else {
            return Ok(());
        };
        let actions = tree.unclosed_actions();
        for action in actions {
            let now = Utc::now();
            let entry = match action {
                UnclosedTurnAction::MissingAssistant { parent_id } => {
                    persist::closing_assistant(self.session_id, parent_id, turn_meta, now, closure)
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
            let record = SessionEntry::from(&entry);
            let settled = session_log::append(log, sessions, tree, &record, |tree| {
                tree.push_message(entry)
            })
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
}
