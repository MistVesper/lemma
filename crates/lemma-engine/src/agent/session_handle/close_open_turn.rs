use chrono::Utc;
use lemma_core::{ApiFormat, Failure};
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
        self.close_turn(
            sessions,
            turn_meta,
            emit_events,
            closure,
            LoadedTree::unclosed_actions,
        )
        .await
    }

    /// Records `failure` on the turn a failed run left open, appending the failed reply even
    /// when the turn's own records never reached the log; when that fails too, the next
    /// [`start_turn`](SessionHandle::start_turn) or tree load closes it.
    pub(crate) async fn close_failed_turn(
        &self,
        sessions: &SessionService,
        turn_meta: (Uuid, &str, ApiFormat),
        failure: &Failure,
    ) {
        let closure = TurnClosure::Failed {
            failure: failure.clone(),
        };
        let closed = self
            .close_turn(
                sessions,
                Some(turn_meta),
                true,
                &closure,
                LoadedTree::failed_turn_actions,
            )
            .await;
        if let Err(err) = closed {
            tracing::warn!(session_id = %self.session_id, error = %err, "failed turn left open");
        }
    }

    async fn close_turn(
        &self,
        sessions: &SessionService,
        turn_meta: Option<(Uuid, &str, ApiFormat)>,
        emit_events: bool,
        closure: &TurnClosure,
        actions_of: fn(&LoadedTree) -> Vec<UnclosedTurnAction>,
    ) -> Result<(), SessionError> {
        let mut state = self.lock_tree().await;
        if state.deleted {
            return Ok(());
        }
        let (tree, log) = self.ensure_loaded(&mut state, sessions).await?;
        let actions = actions_of(tree);
        self.append_closing_records(
            tree,
            log,
            sessions,
            turn_meta,
            emit_events,
            closure,
            actions,
        )
        .await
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
        let actions = tree.unclosed_actions();
        self.append_closing_records(
            tree,
            log,
            sessions,
            turn_meta,
            emit_events,
            closure,
            actions,
        )
        .await
    }

    #[expect(
        clippy::too_many_arguments,
        reason = "appends the closing records under the handle's own tree and log"
    )]
    async fn append_closing_records(
        &self,
        tree: &mut LoadedTree,
        log: &mut Option<File>,
        sessions: &SessionService,
        turn_meta: Option<(Uuid, &str, ApiFormat)>,
        emit_events: bool,
        closure: &TurnClosure,
        actions: Vec<UnclosedTurnAction>,
    ) -> Result<(), SessionError> {
        let Some(mut current_leaf) = tree.meta.leaf_id else {
            return Ok(());
        };
        let mut entries = Vec::with_capacity(actions.len());
        for action in actions {
            let now = Utc::now();
            let entry = match action {
                UnclosedTurnAction::ClosingAssistant => persist::closing_assistant(
                    self.session_id,
                    current_leaf,
                    turn_meta,
                    now,
                    closure,
                ),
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
            current_leaf = entry.id;
            entries.push(entry);
        }
        if entries.is_empty() {
            return Ok(());
        }
        let records: Vec<SessionEntry> = entries.iter().map(SessionEntry::from).collect();
        let settled = session_log::append(log, sessions, tree, &records, |tree| {
            entries
                .into_iter()
                .map(|entry| tree.push_message(entry))
                .collect::<Vec<_>>()
        })
        .await?;
        if emit_events {
            for message in settled {
                self.slot.emit_at(
                    message.created_at,
                    SessionEventKind::MessageSettled { message },
                );
            }
        }
        Ok(())
    }
}
