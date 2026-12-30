#![deny(clippy::wildcard_enum_match_arm)]

use std::mem;

use lemma_core::wire::{
    AbortSessionRequest, BranchTarget, InputDelivery, InputDisposition, Request, SendInputReply,
    SendInputRequest,
};

use crate::activity::Activity;
use crate::client_failure::ClientFailure;
use crate::input_rejection::InputRejection;
use crate::outbox::{PendingCall, Start};
use crate::question::Question;
use crate::surface_input::{RegenerateInput, SubmitInput, TurnTarget};

use super::lifecycle::Lifecycle;
use super::{HeldInput, SessionSurface, Urgency};

impl SessionSurface {
    pub(super) fn submit(&mut self, input: SubmitInput, urgency: Urgency, now_ms: i64) {
        let SubmitInput { text, target } = input;
        if text.trim().is_empty() {
            return;
        }
        let Some(target) = target.filter(|_| self.is_active()) else {
            self.restore_draft(text);
            return;
        };
        let input = HeldInput {
            text,
            target,
            urgency,
        };
        self.deliver(input, now_ms);
    }

    /// Delivers the held messages unless they still wait for a call.
    pub(super) fn deliver_held(&mut self, now_ms: i64) {
        for input in mem::take(&mut self.held) {
            self.deliver(input, now_ms);
        }
    }

    fn deliver(&mut self, input: HeldInput, now_ms: i64) {
        if self.awaits_call() {
            self.held.push(input);
            return;
        }
        if matches!(self.lifecycle, Lifecycle::LoadFailed(_)) {
            self.restore_draft(input.text);
            return;
        }
        if matches!(self.activity, Activity::Running(_)) {
            self.queue(input);
            return;
        }
        let rewind = self.lifecycle.take_rewind();
        let branch = rewind.as_ref().map_or(BranchTarget::ActiveLeaf, |rewind| {
            branch_under(rewind.parent_id.clone())
        });
        let start = Start {
            leaf_id: self.transcript.tree.leaf_id().map(str::to_owned),
            rewind,
            typed: true,
        };
        self.start(start, input.text, input.target, branch, now_ms);
    }

    /// # Errors
    ///
    /// Why the question cannot be asked again; without a target nothing is asked for.
    pub(super) fn regenerate(
        &mut self,
        input: RegenerateInput,
        now_ms: i64,
    ) -> Result<(), InputRejection> {
        let Some(target) = input.target else {
            return Ok(());
        };
        self.ensure_free()?;
        let tree = &self.transcript.tree;
        let (text, parent_id) = tree
            .question(&input.question_id)
            .ok_or(InputRejection::UnknownMessage)?;
        self.cancel_rewind();
        let start = Start {
            leaf_id: self.transcript.tree.leaf_id().map(str::to_owned),
            rewind: None,
            typed: false,
        };
        self.transcript.tree.select(parent_id.as_deref());
        self.start(start, text, target, branch_under(parent_id), now_ms);
        Ok(())
    }

    /// Sends `text` as the question of a new turn under the active leaf and shows it at once.
    fn start(
        &mut self,
        start: Start,
        text: String,
        target: TurnTarget,
        branch: BranchTarget,
        now_ms: i64,
    ) {
        let request = self.send_input(text.clone(), target, InputDelivery::Start, branch);
        let ticket = self.outbox.call(request, PendingCall::Start(start));
        self.transcript.ask(Question {
            key: format!("turn-{ticket}"),
            id: None,
            text,
            asked_at: now_ms,
        });
        self.activity = Activity::Sending {
            stop_requested: false,
        };
    }

    pub(super) fn start_accepted(&mut self, message_id: String) {
        let stop_requested = matches!(
            self.activity,
            Activity::Sending {
                stop_requested: true
            }
        );
        if let Some(question) = &mut self.transcript.tail.question {
            question.id = Some(message_id.clone());
            self.turns.keep_key(message_id, question.key.clone());
        }
        self.begin_run();
        if stop_requested {
            self.abort();
        }
    }

    /// Undoes the turn. A disconnected engine may have started it, which loading the messages
    /// finds out.
    pub(super) fn start_failed(&mut self, start: Start, failure: ClientFailure) {
        self.activity = Activity::Idle;
        let question = self.transcript.tail.question.take();
        self.transcript.drop_remains();
        self.transcript.tree.select(start.leaf_id.as_deref());
        self.lifecycle = Lifecycle::Ready {
            rewind: start.rewind,
        };
        let typed = question.filter(|_| start.typed);
        self.return_held(typed.map(|question| question.text));
        let may_have_started = failure == ClientFailure::EngineDisconnected;
        self.notify(failure);
        if may_have_started {
            self.list_messages();
        }
    }

    fn queue(&mut self, input: HeldInput) {
        let HeldInput {
            text,
            target,
            urgency,
        } = input;
        let delivery = match urgency {
            Urgency::Steer => InputDelivery::Steer,
            Urgency::FollowUp => InputDelivery::FollowUp,
        };
        let request = self.send_input(text.clone(), target, delivery, BranchTarget::ActiveLeaf);
        self.outbox.call(request, PendingCall::Queue(text));
    }

    /// Follows the turn the engine started with a queued message because the run had ended.
    pub(super) fn queue_accepted(&mut self, text: String, reply: SendInputReply, now_ms: i64) {
        let has_settled = self.transcript.tree.find(&reply.message_id).is_some();
        if reply.disposition != InputDisposition::Started || has_settled {
            return;
        }
        let question = Question::accepted(reply.message_id, text, now_ms);
        if let Activity::Running(run) = &mut self.activity {
            run.successor = Some(question);
        } else {
            self.follow(question);
        }
    }

    pub(super) fn stop(&mut self) {
        match &mut self.activity {
            Activity::Idle => {}
            Activity::Sending { stop_requested } => *stop_requested = true,
            Activity::Running(_) => self.abort(),
        }
    }

    fn abort(&mut self) {
        let is_aborting = self
            .outbox
            .awaits(|call| matches!(call, PendingCall::Abort));
        if !is_aborting {
            let request = AbortSessionRequest {
                session_id: self.session_id.clone(),
            };
            self.outbox
                .call(Request::AbortSession(request), PendingCall::Abort);
        }
    }

    fn send_input(
        &self,
        content: String,
        target: TurnTarget,
        delivery: InputDelivery,
        branch: BranchTarget,
    ) -> Request {
        Request::SendInput(SendInputRequest {
            session_id: self.session_id.clone(),
            content,
            endpoint_id: target.choice.endpoint_id,
            model: target.choice.model,
            delivery,
            branch,
            web_search_mode: target.web_search_mode,
            params: target.params,
        })
    }
}

fn branch_under(parent_id: Option<String>) -> BranchTarget {
    parent_id.map_or(BranchTarget::Root, BranchTarget::Message)
}
