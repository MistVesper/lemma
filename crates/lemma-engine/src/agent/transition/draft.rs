use std::sync::Arc;

use chrono::{DateTime, FixedOffset, Utc};
use lemma_core::ToolCall;
use lemma_store::session::Message as StoredMessage;
use uuid::Uuid;

use crate::agent::context_source;
use crate::agent::loaded_tree::LoadedTree;
use crate::agent::persist;
use crate::agent::run::Run;
use crate::agent::session_event::{SessionEventKind, TurnOutcome};
use crate::agent::stream::{StepEnd, StepOutcome};
use crate::agent::tool_runtime::ToolOutcome;
use crate::agent::turn::Turn;

use super::Change;

const CANCELLED: &str = "Cancelled.";

/// A change being put together; every saved message becomes the leaf the next one follows.
pub(super) struct Draft<'tree, A, I> {
    pub(super) leaf_id: Option<Uuid>,
    tree: &'tree LoadedTree,
    now: DateTime<FixedOffset>,
    new_id: I,
    pub(super) change: Change<A>,
}

impl<'tree, A, I: FnMut() -> Uuid> Draft<'tree, A, I> {
    pub(super) fn new(tree: &'tree LoadedTree, now: DateTime<FixedOffset>, new_id: I) -> Self {
        Self {
            leaf_id: tree.meta.leaf_id,
            tree,
            now,
            new_id,
            change: Change {
                messages: Vec::new(),
                events: Vec::new(),
                run: None,
                outcome: None,
                at: now.to_utc(),
            },
        }
    }

    pub(super) fn event(&mut self, at: DateTime<Utc>, kind: SessionEventKind) {
        self.change.events.push((at, kind));
    }

    pub(super) fn queue_updated(&mut self, run: &Run<A>) {
        let items = run.queued();
        self.event(self.change.at, SessionEventKind::QueueUpdated { items });
    }

    pub(super) fn message(&mut self, message: StoredMessage) {
        self.leaf_id = Some(message.id);
        let message = Arc::new(message);
        self.change.messages.push(Arc::clone(&message));
        self.event(
            message.created_at,
            SessionEventKind::MessageSettled { message },
        );
    }

    pub(super) fn reply(
        &mut self,
        id: Uuid,
        turn: Option<&Turn<A>>,
        outcome: StepOutcome,
        created_at: DateTime<Utc>,
    ) {
        let parent_id = self.leaf_id;
        self.message(persist::assistant(id, parent_id, turn, outcome, created_at));
    }

    pub(super) fn tool_result(
        &mut self,
        call: &ToolCall,
        outcome: ToolOutcome,
        started_at: DateTime<Utc>,
    ) {
        let (id, at) = ((self.new_id)(), self.change.at);
        let body = persist::tool_result(call, outcome, started_at, at);
        self.message(persist::settled(id, self.leaf_id, body, at));
    }

    pub(super) fn unrun_call(&mut self, call: &ToolCall, reason: &str) {
        self.tool_result(call, ToolOutcome::error(reason.to_owned()), self.change.at);
    }

    /// Answers the calls left open at the active leaf, then ends the turn with an empty reply.
    pub(super) fn close(&mut self, turn: Option<&Turn<A>>, end: StepEnd) {
        for (_, call) in self.tree.active_calls() {
            self.unrun_call(call, CANCELLED);
        }
        let (id, at) = ((self.new_id)(), self.change.at);
        self.reply(id, turn, StepOutcome::empty(end, at), at);
    }

    pub(super) fn begin_queued_turn(&mut self, run: Run<A>) {
        self.queue_updated(&run);
        self.begin_turn(run);
    }

    /// Saves the user message of `run`, with the context when it differs from the last one
    /// recorded on the branch the message continues.
    pub(super) fn begin_turn(&mut self, run: Run<A>) {
        let (turn, at) = (&run.turn, self.change.at);
        self.event(
            at,
            SessionEventKind::TurnStarted {
                message_id: turn.message_id,
                parent_id: self.leaf_id,
                content: turn.content.clone(),
                provider_id: turn.provider_id,
                model: turn.model.clone(),
            },
        );
        let drafted = self.change.messages.first();
        let saved_leaf_id = drafted.map_or(self.leaf_id, |message| message.parent_id);
        let recorded = self.tree.nearest_context_update(saved_leaf_id);
        let body = persist::user(turn.content.clone());
        self.message(StoredMessage {
            context_update: context_source::changed_context(
                recorded,
                &run.directories,
                run.shell,
                self.now,
            ),
            ..persist::settled(turn.message_id, self.leaf_id, body, at)
        });
        self.change.run = Some(run);
    }

    pub(super) fn finish(&mut self, mut run: Run<A>, outcome: TurnOutcome, at: DateTime<Utc>) {
        self.change.at = at;
        if run.has_queued() {
            run.clear_queue();
            self.queue_updated(&run);
        }
        let terminal = match &outcome {
            TurnOutcome::Done => SessionEventKind::TurnDone,
            TurnOutcome::Aborted => SessionEventKind::TurnAborted,
            TurnOutcome::Error { failure } => SessionEventKind::TurnError {
                failure: failure.clone(),
            },
        };
        self.event(at, terminal);
        self.change.outcome = Some(outcome);
    }
}
