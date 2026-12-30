#![deny(clippy::wildcard_enum_match_arm)]

use std::sync::Arc;

use chrono::{DateTime, FixedOffset, Utc};
use lemma_core::ToolCall;
use lemma_session::{LoadedTree, Message as StoredMessage};
use uuid::Uuid;

use crate::agent::run::Run;
use crate::agent::session_event::{EndedRun, SessionEventKind, TurnOutcome};
use crate::agent::stream::{StepEnd, StepOutcome};
use crate::agent::tool_runtime::ToolOutcome;
use crate::agent::turn::Turn;
use crate::agent::{context_source, persist};

use super::{Change, RunAfter};

const CANCELLED: &str = "Cancelled.";

/// A change being put together; every saved message becomes the leaf the next one follows.
pub(super) struct Draft<'tree, I> {
    pub(super) leaf_id: Option<Uuid>,
    tree: &'tree LoadedTree,
    now: DateTime<FixedOffset>,
    new_id: I,
    pub(super) messages: Vec<Arc<StoredMessage>>,
    events: Vec<(DateTime<Utc>, SessionEventKind)>,
}

impl<'tree, I: FnMut() -> Uuid> Draft<'tree, I> {
    pub(super) fn new(tree: &'tree LoadedTree, now: DateTime<FixedOffset>, new_id: I) -> Self {
        Self {
            leaf_id: tree.meta().leaf_id,
            tree,
            now,
            new_id,
            messages: Vec::new(),
            events: Vec::new(),
        }
    }

    pub(super) fn event(&mut self, at: DateTime<Utc>, kind: SessionEventKind) {
        self.events.push((at, kind));
    }

    pub(super) fn queue_updated(&mut self, run: &Run, at: DateTime<Utc>) {
        let items = run.queued();
        self.event(at, SessionEventKind::QueueUpdated { items });
    }

    pub(super) fn message(&mut self, message: StoredMessage) {
        self.leaf_id = Some(message.id);
        let message = Arc::new(message);
        self.messages.push(Arc::clone(&message));
        self.event(
            message.created_at,
            SessionEventKind::MessageSettled { message },
        );
    }

    pub(super) fn reply(
        &mut self,
        id: Uuid,
        turn: Option<&Turn>,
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
        let (id, at) = ((self.new_id)(), self.now.to_utc());
        let body = persist::tool_result(call, outcome, started_at, at);
        self.message(persist::settled(id, self.leaf_id, body, at));
    }

    pub(super) fn unrun_call(&mut self, call: &ToolCall, reason: &str) {
        self.tool_result(
            call,
            ToolOutcome::error(reason.to_owned()),
            self.now.to_utc(),
        );
    }

    /// Answers the calls left open at the active leaf, then ends the turn with an empty reply.
    pub(super) fn close(&mut self, turn: Option<&Turn>, end: StepEnd) {
        for (_, call) in self.tree.active_calls() {
            self.unrun_call(call, CANCELLED);
        }
        let (id, at) = ((self.new_id)(), self.now.to_utc());
        self.reply(id, turn, StepOutcome::empty(end, at), at);
    }

    pub(super) fn begin_queued_turn(mut self, run: Run) -> Change {
        self.queue_updated(&run, self.now.to_utc());
        self.begin_turn(run)
    }

    /// Saves the user message of `run`, with the context when it differs from the last one
    /// recorded on the branch the message continues.
    pub(super) fn begin_turn(mut self, run: Run) -> Change {
        let (turn, at) = (&run.turn, self.now.to_utc());
        self.event(
            at,
            SessionEventKind::TurnStarted {
                message_id: turn.message_id,
                parent_id: self.leaf_id,
                content: turn.content.clone(),
                endpoint_id: turn.endpoint_id.clone(),
                model: turn.model.clone(),
            },
        );
        let drafted = self.messages.first();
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
        self.keep(run)
    }

    /// Goes on with `run`.
    pub(super) fn keep(self, run: Run) -> Change {
        self.change(RunAfter::Active(run))
    }

    /// Ends `run` at `at`, dropping what is queued behind it.
    pub(super) fn finish(
        mut self,
        mut run: Run,
        outcome: TurnOutcome,
        at: DateTime<Utc>,
    ) -> Change {
        if run.has_queued() {
            run.clear_queue();
            self.queue_updated(&run, at);
        }
        let terminal = match &outcome {
            TurnOutcome::Done => SessionEventKind::TurnDone,
            TurnOutcome::Aborted => SessionEventKind::TurnAborted,
            TurnOutcome::Error { failure } => SessionEventKind::TurnError {
                failure: failure.clone(),
            },
        };
        self.event(at, terminal);
        self.change(RunAfter::Ended(EndedRun {
            outcome,
            ended_at: at,
        }))
    }

    fn change(self, after: RunAfter) -> Change {
        Change {
            messages: self.messages,
            events: self.events,
            after,
        }
    }
}
