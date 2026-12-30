#![deny(clippy::wildcard_enum_match_arm)]

mod branching;
mod controlling;
mod editing;
mod lifecycle;
mod loading;
mod output;
mod sending;
mod watching;

use std::mem;

use lemma_core::wire::Session;
use lemma_core::{Failure, FailureReason};

use crate::activity::Activity;
use crate::call_answer::{CallAnswer, MismatchedReply};
use crate::client_failure::ClientFailure;
use crate::composer_control::ComposerControl;
use crate::input_rejection::InputRejection;
use crate::inspection::Inspection;
use crate::outbox::{Outbox, PendingCall};
use crate::surface_effect::SurfaceEffect;
use crate::surface_input::{CallReply, EffectFailure, SurfaceInput, TurnTarget};
use crate::surface_output::SurfaceOutput;
use crate::touched::Touched;
use crate::transcript::Transcript;
use crate::tree_row::TreeRow;
use crate::tree_rows;
use crate::turn_list::TurnList;

use self::controlling::Follow;
use self::lifecycle::Lifecycle;

const MISMATCHED_REPLY: &str = "the reply does not answer the request of its ticket";

/// View state of one open session.
///
/// The client creates one surface per opened session, applies [`SurfaceInput::Load`] first, and
/// performs the effects of every output in order. It also passes on every row of the session
/// list that describes the session. The session tree holds only messages the engine settled: a
/// question on its way, a streaming reply, and a failed watch are shown without entering it.
///
/// While another client controls the session, the surface observes it: the composer is locked
/// and shows the draft that client writes, and its turns and edits are loaded as they happen.
#[derive(Debug)]
pub struct SessionSurface {
    session_id: String,
    lifecycle: Lifecycle,
    transcript: Transcript,
    activity: Activity,
    control: ComposerControl,
    /// Draft the locked composer shows; `None` until the first one arrives.
    mirrored: Option<String>,
    /// The session as the list last described it.
    last_row: Option<Session>,
    follow: Follow,
    /// Messages waiting for a call that decides what they attach to, in the order given.
    held: Vec<HeldInput>,
    turns: TurnList,
    inspection: Option<Inspection>,
    outbox: Outbox,
}

#[derive(Debug)]
struct HeldInput {
    text: String,
    target: TurnTarget,
    urgency: Urgency,
}

/// How a message reaches a running turn; an idle session starts a turn with either.
#[derive(Debug, Clone, Copy)]
enum Urgency {
    Steer,
    FollowUp,
}

impl SessionSurface {
    /// Creates the surface of session `session_id` before anything is loaded.
    #[must_use]
    pub fn new(session_id: String) -> Self {
        Self {
            session_id,
            lifecycle: Lifecycle::Opening,
            transcript: Transcript::default(),
            activity: Activity::Idle,
            control: ComposerControl::Active,
            mirrored: None,
            last_row: None,
            follow: Follow::Nothing,
            held: Vec::new(),
            turns: TurnList::default(),
            inspection: None,
            outbox: Outbox::default(),
        }
    }

    /// Applies `input` at `now_ms`, milliseconds since the Unix epoch, and returns what changed
    /// and what the client does next.
    #[must_use = "the output carries effects the client has to perform"]
    pub fn apply(&mut self, input: SurfaceInput, now_ms: i64) -> SurfaceOutput {
        let (touched, rejected) = match self.reduce(input, now_ms) {
            Ok(touched) => (touched, None),
            Err(rejection) => {
                self.explain(rejection);
                (Touched::NOTHING, Some(rejection))
            }
        };
        self.follow_listed();
        self.output(touched, rejected)
    }

    /// The rows of the session tree, from the roots down with the active path first at every
    /// fork. Messages the engine has not settled are absent.
    #[must_use]
    pub fn tree(&self) -> Vec<TreeRow> {
        tree_rows::tree_rows(&self.transcript.tree)
    }

    /// # Errors
    ///
    /// Why the session does not take a change the user asked for, which then changes nothing.
    fn reduce(&mut self, input: SurfaceInput, now_ms: i64) -> Result<Touched, InputRejection> {
        match input {
            SurfaceInput::Load => self.load(),
            SurfaceInput::Submit(input) => self.submit(input, Urgency::FollowUp, now_ms),
            SurfaceInput::Steer(input) => self.submit(input, Urgency::Steer, now_ms),
            SurfaceInput::Regenerate(input) => self.regenerate(input, now_ms)?,
            SurfaceInput::Stop => self.stop(),
            SurfaceInput::SelectLeaf(message_id) => self.select_leaf(message_id)?,
            SurfaceInput::Rewind(input) => self.start_rewind(input)?,
            SurfaceInput::CancelRewind => self.cancel_rewind(),
            SurfaceInput::SetLabel(input) => self.set_label(input)?,
            SurfaceInput::Inspect(step_id) => {
                self.inspection = step_id.map(Inspection::new);
                return Ok(Touched::DETAIL);
            }
            SurfaceInput::Listed(session) => return Ok(self.listed(session)),
            SurfaceInput::TakeControl => self.take_control(),
            SurfaceInput::Close => self.close(),
            SurfaceInput::CallReplied(reply) => self.call_replied(reply, now_ms),
            SurfaceInput::CallFailed(failed) => self.call_failed(failed, now_ms),
            SurfaceInput::FrameArrived(batch) => return Ok(self.frame_arrived(batch)),
            SurfaceInput::WatchEnded(ticket) => self.watch_ended(ticket),
            SurfaceInput::WatchFailed(failed) => self.watch_failed(failed),
            SurfaceInput::RetryElapsed(ticket) => self.retry_elapsed(ticket),
        }
        Ok(Touched::ALL)
    }

    fn call_replied(&mut self, answer: CallReply, now_ms: i64) {
        let Some(call) = self.outbox.answered(answer.ticket) else {
            return;
        };
        match call.pair(*answer.reply) {
            Ok(CallAnswer::Loaded(reply)) => self.loaded(reply),
            Ok(CallAnswer::LoadAbandoned(control)) => self.load_abandoned(control),
            Ok(CallAnswer::Started(reply)) => self.start_accepted(reply.message_id),
            Ok(CallAnswer::Queued { text, reply }) => self.queue_accepted(text, reply, now_ms),
            Ok(CallAnswer::Aborted) => {}
            Ok(CallAnswer::LeafSelected(session)) => self.leaf_selected(session.leaf_id.as_deref()),
            Ok(CallAnswer::Labeled(message)) => {
                let tree = &mut self.transcript.tree;
                tree.set_label(&message.id, message.label);
            }
            Ok(CallAnswer::ControlTaken(session)) => self.control_answered(session),
            Ok(CallAnswer::ControlReclaimed(session)) => self.control_reclaimed(session),
            Err(MismatchedReply { call }) => {
                let detail = MISMATCHED_REPLY.to_owned();
                let failure = Failure::new(FailureReason::Internal, detail);
                self.undo_call(call, ClientFailure::Answered(failure));
            }
        }
        self.deliver_held(now_ms);
    }

    fn call_failed(&mut self, failed: EffectFailure, now_ms: i64) {
        let EffectFailure { ticket, failure } = failed;
        let Some(call) = self.outbox.answered(ticket) else {
            return;
        };
        self.undo_call(call, failure);
        self.deliver_held(now_ms);
    }

    /// Takes back what `call`, which failed with `failure`, was to change.
    fn undo_call(&mut self, call: PendingCall, failure: ClientFailure) {
        let has_lost_control = failure.names_another_controller();
        match call {
            PendingCall::Load => self.load_failed(failure),
            PendingCall::Start(start) => self.start_failed(start, failure),
            PendingCall::Queue(text) => {
                self.restore_draft(text);
                self.notify(failure);
            }
            PendingCall::SelectLeaf => {
                self.return_held(None);
                self.notify(failure);
            }
            PendingCall::TakeControl => self.control_refused(failure),
            PendingCall::Abort | PendingCall::SetLabel => self.notify(failure),
            PendingCall::AbandonedLoad | PendingCall::ReclaimControl => {}
        }
        if has_lost_control {
            self.lose_control();
        }
        if !self.is_active() {
            self.drop_rewind();
        }
    }

    /// Whether the session is loaded and idle, and no call decides what the next turn attaches to.
    fn is_settled(&self) -> bool {
        self.lifecycle.is_ready() && matches!(self.activity, Activity::Idle) && !self.awaits_call()
    }

    /// Whether a call in flight decides what the next message attaches to.
    fn awaits_call(&self) -> bool {
        match self.activity {
            Activity::Running(_) => false,
            Activity::Sending { .. } => true,
            Activity::Idle => {
                self.lifecycle.is_loading()
                    || self.outbox.awaits(|call| match call {
                        PendingCall::Load | PendingCall::Queue(_) | PendingCall::SelectLeaf => true,
                        PendingCall::AbandonedLoad
                        | PendingCall::Start(_)
                        | PendingCall::Abort
                        | PendingCall::SetLabel
                        | PendingCall::TakeControl
                        | PendingCall::ReclaimControl => false,
                    })
            }
        }
    }

    fn notify(&mut self, failure: ClientFailure) {
        self.outbox.push(SurfaceEffect::Notify(failure));
    }

    fn restore_draft(&mut self, text: String) {
        self.outbox.push(SurfaceEffect::RestoreDraft(text));
    }

    /// Returns `typed` and every held message to the composer in one piece, because a second
    /// restore would find it filled.
    fn return_held(&mut self, typed: Option<String>) {
        let held = mem::take(&mut self.held);
        let texts: Vec<String> = typed
            .into_iter()
            .chain(held.into_iter().map(|input| input.text))
            .collect();
        if !texts.is_empty() {
            self.restore_draft(texts.join("\n\n"));
        }
    }
}
