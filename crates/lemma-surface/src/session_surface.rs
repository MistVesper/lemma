mod branching;
mod loading;
mod output;
mod sending;
mod watching;

use std::mem;

use lemma_core::wire::Reply;

use crate::activity::Activity;
use crate::client_failure::ClientFailure;
use crate::inspection::Inspection;
use crate::outbox::{Outbox, PendingCall};
use crate::rewind::Rewind;
use crate::surface_effect::SurfaceEffect;
use crate::surface_input::{CallReply, EffectFailure, SurfaceInput, TurnTarget};
use crate::surface_output::SurfaceOutput;
use crate::surface_status::SurfacePhase;
use crate::touched::Touched;
use crate::transcript::Transcript;
use crate::tree_row::TreeRow;
use crate::tree_rows;
use crate::turn_list::TurnList;

/// View state of one open session.
///
/// The client creates one surface per opened session, applies [`SurfaceInput::Load`] first, and
/// performs the effects of every output in order. The session tree holds only messages the
/// engine settled: a question on its way, a streaming reply, and a failed watch are shown
/// without entering it.
#[derive(Debug)]
pub struct SessionSurface {
    session_id: String,
    phase: SurfacePhase,
    transcript: Transcript,
    activity: Activity,
    rewind: Option<Rewind>,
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
            phase: SurfacePhase::Loading,
            transcript: Transcript::default(),
            activity: Activity::Idle,
            rewind: None,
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
        let touched = self.reduce(input, now_ms);
        self.output(touched)
    }

    /// The rows of the session tree, from the roots down with the active path first at every
    /// fork. Messages the engine has not settled are absent.
    #[must_use]
    pub fn tree(&self) -> Vec<TreeRow> {
        tree_rows::tree_rows(&self.transcript.tree)
    }

    fn reduce(&mut self, input: SurfaceInput, now_ms: i64) -> Touched {
        match input {
            SurfaceInput::Load => self.load(),
            SurfaceInput::Submit(input) => self.submit(input, Urgency::FollowUp, now_ms),
            SurfaceInput::Steer(input) => self.submit(input, Urgency::Steer, now_ms),
            SurfaceInput::Regenerate(input) => self.regenerate(input, now_ms),
            SurfaceInput::Stop => self.stop(),
            SurfaceInput::SelectLeaf(message_id) => self.select_leaf(message_id),
            SurfaceInput::Rewind(input) => self.start_rewind(input),
            SurfaceInput::CancelRewind => self.cancel_rewind(),
            SurfaceInput::SetLabel(input) => self.set_label(input),
            SurfaceInput::Inspect(step_id) => {
                self.inspection = step_id.map(Inspection::new);
                return Touched::DETAIL;
            }
            SurfaceInput::Close => self.close(),
            SurfaceInput::CallReplied(reply) => self.call_replied(reply, now_ms),
            SurfaceInput::CallFailed(failed) => self.call_failed(failed, now_ms),
            SurfaceInput::FrameArrived(batch) => return self.frame_arrived(batch),
            SurfaceInput::WatchEnded(ticket) => self.watch_ended(ticket),
            SurfaceInput::WatchFailed(failed) => self.watch_failed(failed),
            SurfaceInput::RetryElapsed(ticket) => self.retry_elapsed(ticket),
        }
        Touched::ALL
    }

    fn call_replied(&mut self, answer: CallReply, now_ms: i64) {
        let Some(call) = self.outbox.answered(answer.ticket) else {
            return;
        };
        match (call, *answer.reply) {
            (PendingCall::Load, Reply::ListMessages(reply)) => self.loaded(reply),
            (PendingCall::Start(_), Reply::SendInput(reply)) => {
                self.start_accepted(reply.message_id);
            }
            (PendingCall::Queue(text), Reply::SendInput(reply)) => {
                self.queue_accepted(text, reply, now_ms);
            }
            (PendingCall::SelectLeaf, Reply::SetSessionLeaf(session)) => {
                self.leaf_selected(session.leaf_id.as_deref());
            }
            (PendingCall::SetLabel, Reply::SetMessageLabel(message)) => {
                let tree = &mut self.transcript.tree;
                tree.set_label(&message.id, message.label);
            }
            _ => {}
        }
        self.deliver_held(now_ms);
    }

    fn call_failed(&mut self, failed: EffectFailure, now_ms: i64) {
        let EffectFailure { ticket, failure } = failed;
        let Some(call) = self.outbox.answered(ticket) else {
            return;
        };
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
            PendingCall::Abort | PendingCall::SetLabel => self.notify(failure),
        }
        self.deliver_held(now_ms);
    }

    /// Whether the session is loaded and idle, and no call decides what the next turn attaches to.
    fn is_free(&self) -> bool {
        self.phase == SurfacePhase::Ready
            && matches!(self.activity, Activity::Idle)
            && !self.awaits_call()
    }

    /// Whether a call in flight decides what the next message attaches to.
    fn awaits_call(&self) -> bool {
        match self.activity {
            Activity::Running(_) => false,
            Activity::Sending { .. } => true,
            Activity::Idle => {
                self.phase == SurfacePhase::Loading
                    || self.outbox.awaits(|call| match call {
                        PendingCall::Load | PendingCall::Queue(_) | PendingCall::SelectLeaf => true,
                        PendingCall::Start(_) | PendingCall::Abort | PendingCall::SetLabel => false,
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
