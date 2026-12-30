//! A client that performs no effect by itself: a test answers each one.

use std::mem;

use lemma_core::wire::{
    InputDisposition, ListMessagesReply, Message, Reply, Request, SendInputReply, SendInputRequest,
    SessionEvent, SessionEventKind, SessionEvents, SessionFrame, SessionReset, WatchSessionRequest,
};
use lemma_core::{Failure, FailureReason, TurnParams, WebSearchMode};
use lemma_surface::{
    CallReply, ClientFailure, DetailPatch, EditAvailability, EffectFailure, InputRejection,
    LabelInput, ModelChoice, RegenerateInput, RewindInput, SessionSurface, StepDetail, SubmitInput,
    SurfaceEffect, SurfaceInput, SurfaceOutput, SurfaceStatus, TurnTarget, TurnView, WatchBatch,
};

use crate::messages::{self, ENDPOINT, MODEL};

/// Time every input is applied at.
pub(crate) const NOW: i64 = 900;
/// Epoch of every frame.
pub(crate) const EPOCH: i64 = 7;

pub(crate) struct Host {
    pub(crate) surface: SessionSurface,
    /// The turn list as a client keeps it.
    pub(crate) turns: Vec<TurnView>,
    /// The inspected detail as a client keeps it.
    pub(crate) detail: Option<StepDetail>,
    pub(crate) output: SurfaceOutput,
    /// Effects no test step has taken yet.
    effects: Vec<SurfaceEffect>,
    seq: i64,
}

impl Host {
    /// A surface whose first load is on its way.
    pub(crate) fn loading() -> Self {
        let mut surface = SessionSurface::new("s1".to_owned());
        let mut output = surface.apply(SurfaceInput::Load, NOW);
        Self {
            surface,
            turns: Vec::new(),
            detail: None,
            effects: mem::take(&mut output.effects),
            output,
            seq: 0,
        }
    }

    /// A surface showing `messages` with the last one as its idle leaf.
    pub(crate) fn idle(messages: Vec<Message>) -> Self {
        Self::loaded(messages::snapshot(messages, None))
    }

    /// A surface watching the turn of `messages` that question `active_id` started.
    pub(crate) fn running(messages: Vec<Message>, active_id: &str) -> Self {
        Self::loaded(messages::snapshot(messages, Some(active_id)))
    }

    pub(crate) fn loaded(snapshot: ListMessagesReply) -> Self {
        let mut host = Self::loading();
        host.reply_messages(snapshot);
        host
    }

    pub(crate) fn apply(&mut self, input: SurfaceInput) {
        self.output = self.surface.apply(input, NOW);
        self.effects.append(&mut self.output.effects);
        if let Some(update) = &self.output.turns {
            let keep = usize::try_from(update.keep).unwrap_or(usize::MAX);
            assert!(keep <= self.turns.len(), "keeps {keep} of {:?}", self.turns);
            self.turns.truncate(keep);
            self.turns.extend_from_slice(&update.tail);
        }
        match (&self.output.detail, &mut self.detail) {
            (None, _) => {}
            (Some(DetailPatch::Replace(detail)), shown) => *shown = Some(detail.clone()),
            (
                Some(DetailPatch::Append(text)),
                Some(StepDetail::Prose(shown) | StepDetail::Output(shown)),
            ) => shown.push_str(text),
            (Some(DetailPatch::Append(text)), shown) => panic!("{text} appends to {shown:?}"),
        }
    }

    pub(crate) fn submit(&mut self, text: &str) {
        self.apply(SurfaceInput::Submit(message(text)));
    }

    pub(crate) fn steer(&mut self, text: &str) {
        self.apply(SurfaceInput::Steer(message(text)));
    }

    pub(crate) fn regenerate(&mut self, question_id: &str) {
        self.apply(SurfaceInput::Regenerate(RegenerateInput {
            question_id: question_id.to_owned(),
            target: Some(target()),
        }));
    }

    pub(crate) fn rewind(&mut self, question_id: &str, draft: &str) {
        self.apply(SurfaceInput::Rewind(RewindInput {
            question_id: question_id.to_owned(),
            draft: draft.to_owned(),
        }));
    }

    pub(crate) fn select_leaf(&mut self, message_id: &str) {
        self.apply(SurfaceInput::SelectLeaf(message_id.to_owned()));
    }

    pub(crate) fn set_label(&mut self, message_id: &str, label: &str) {
        self.apply(SurfaceInput::SetLabel(LabelInput {
            message_id: message_id.to_owned(),
            label: label.to_owned(),
        }));
    }

    /// Asserts that a regeneration, another leaf, and a rewind of question `u1` are refused for
    /// `rejection`, which the user is told as `reason`, and that nothing changes.
    pub(crate) fn refuses_edits(
        &mut self,
        rejection: InputRejection,
        reason: Option<FailureReason>,
    ) {
        let expected: Vec<_> = reason.map(refusal).into_iter().collect();
        let (turns, status) = (self.turns.clone(), self.status().clone());
        assert_eq!(
            status.edit,
            EditAvailability::Blocked(rejection),
            "status before the edits"
        );
        let edits: [fn(&mut Self); 3] = [
            |host| host.regenerate("u1"),
            |host| host.select_leaf("u1"),
            |host| host.rewind("u1", "draft"),
        ];
        for edit in edits {
            edit(self);
            assert_eq!(self.output.rejected, Some(rejection), "reason");
            assert_eq!(self.effects(), expected, "notice");
            assert_eq!((&self.turns, self.status()), (&turns, &status), "view");
        }
    }

    /// Takes the pending effects.
    pub(crate) fn effects(&mut self) -> Vec<SurfaceEffect> {
        mem::take(&mut self.effects)
    }

    /// Takes the oldest pending call.
    pub(crate) fn call(&mut self) -> (i32, Request) {
        let position = self
            .effects
            .iter()
            .position(|effect| matches!(effect, SurfaceEffect::Call(_)));
        match position.map(|position| self.effects.remove(position)) {
            Some(SurfaceEffect::Call(call)) => (call.ticket, call.request),
            _ => panic!("no call among {:?}", self.effects),
        }
    }

    /// Takes the oldest pending call, which sends a message.
    pub(crate) fn sent(&mut self) -> (i32, SendInputRequest) {
        match self.call() {
            (ticket, Request::SendInput(request)) => (ticket, request),
            (_, other) => panic!("{other:?} sends no message"),
        }
    }

    /// Takes the pending watch.
    pub(crate) fn watch(&mut self) -> (i32, WatchSessionRequest) {
        let position = self
            .effects
            .iter()
            .position(|effect| matches!(effect, SurfaceEffect::Watch(_)));
        match position.map(|position| self.effects.remove(position)) {
            Some(SurfaceEffect::Watch(watch)) => (watch.ticket, watch.request),
            _ => panic!("no watch among {:?}", self.effects),
        }
    }

    /// Takes the only pending effect, a delay.
    pub(crate) fn delay(&mut self) -> (i32, i64) {
        match self.effects()[..] {
            [SurfaceEffect::RetryAfter(retry)] => (retry.ticket, retry.delay_ms),
            ref other => panic!("{other:?} is not one delay"),
        }
    }

    pub(crate) fn reply(&mut self, ticket: i32, reply: Reply) {
        self.apply(SurfaceInput::CallReplied(CallReply {
            ticket,
            reply: Box::new(reply),
        }));
    }

    /// Answers the pending load.
    pub(crate) fn reply_messages(&mut self, snapshot: ListMessagesReply) {
        let (ticket, request) = self.call();
        assert!(matches!(request, Request::ListMessages(_)), "{request:?}");
        self.reply(ticket, Reply::ListMessages(snapshot));
    }

    /// Accepts the message of call `ticket` as `message_id`.
    pub(crate) fn accept(&mut self, ticket: i32, message_id: &str, disposition: InputDisposition) {
        self.reply(
            ticket,
            Reply::SendInput(SendInputReply {
                message_id: message_id.to_owned(),
                disposition,
            }),
        );
    }

    pub(crate) fn fail_call(&mut self, ticket: i32, failure: ClientFailure) {
        self.apply(SurfaceInput::CallFailed(EffectFailure { ticket, failure }));
    }

    pub(crate) fn fail_watch(&mut self, ticket: i32, failure: ClientFailure) {
        self.apply(SurfaceInput::WatchFailed(EffectFailure { ticket, failure }));
    }

    /// Delivers `kinds` as one frame of watch `ticket`, one millisecond apart.
    pub(crate) fn frame(&mut self, ticket: i32, kinds: Vec<SessionEventKind>) {
        let events = kinds
            .into_iter()
            .map(|kind| {
                self.seq += 1;
                SessionEvent {
                    seq: self.seq,
                    occurred_at: 1_000 + self.seq,
                    kind,
                }
            })
            .collect();
        let epoch = EPOCH;
        self.deliver(
            ticket,
            SessionFrame::Events(SessionEvents { epoch, events }),
        );
    }

    pub(crate) fn reset(&mut self, ticket: i32) {
        self.seq = 0;
        self.deliver(ticket, SessionFrame::Reset(SessionReset { epoch: EPOCH }));
    }

    fn deliver(&mut self, ticket: i32, frame: SessionFrame) {
        self.apply(SurfaceInput::FrameArrived(WatchBatch { ticket, frame }));
    }

    pub(crate) fn status(&self) -> &SurfaceStatus {
        &self.output.status
    }

    pub(crate) fn is_reconnecting(&self) -> Option<bool> {
        self.status().run.as_ref().map(|run| run.reconnecting)
    }

    pub(crate) fn questions(&self) -> Vec<&str> {
        self.turns
            .iter()
            .map(|turn| turn.question.as_str())
            .collect()
    }

    pub(crate) fn last_turn(&self) -> &TurnView {
        match self.turns.last() {
            Some(turn) => turn,
            None => panic!("no turn is shown"),
        }
    }

    pub(crate) fn last_reply(&self) -> &str {
        let reply = self.last_turn().reply.as_ref();
        reply.map_or("", |reply| &reply.text)
    }

    /// Ids of the messages in the session tree, one per row.
    pub(crate) fn tree_ids(&self) -> Vec<String> {
        self.surface.tree().into_iter().map(|row| row.id).collect()
    }
}

/// The notice that the session did not take an action for `reason`.
pub(crate) fn refusal(reason: FailureReason) -> SurfaceEffect {
    SurfaceEffect::Notify(ClientFailure::Answered(Failure::new(reason, String::new())))
}

pub(crate) fn target() -> TurnTarget {
    TurnTarget {
        choice: ModelChoice {
            endpoint_id: ENDPOINT.to_owned(),
            model: MODEL.to_owned(),
        },
        web_search_mode: WebSearchMode::Tool,
        params: TurnParams::ModelDefaults,
    }
}

fn message(text: &str) -> SubmitInput {
    SubmitInput {
        text: text.to_owned(),
        target: Some(target()),
    }
}
