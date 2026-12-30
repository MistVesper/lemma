use std::collections::HashMap;
use std::mem;

use lemma_core::wire::{Request, WatchSessionRequest};

use crate::rewind::Rewind;
use crate::run::{Cursor, Link};
use crate::surface_effect::{CallEffect, RetryEffect, SurfaceEffect, WatchEffect};

/// Effects the client has not received yet, and the calls whose answers are awaited.
#[derive(Debug, Default)]
pub(crate) struct Outbox {
    effects: Vec<SurfaceEffect>,
    calls: HashMap<i32, PendingCall>,
    last_ticket: i32,
}

/// A call whose answer has not arrived.
#[derive(Debug)]
pub(crate) enum PendingCall {
    Load,
    /// The first load of a surface that was closed before the answer, which tells whether the
    /// engine gave this client control.
    AbandonedLoad,
    Start(Start),
    /// Queues this text on the running turn.
    Queue(String),
    Abort,
    SelectLeaf,
    SetLabel,
    TakeControl,
    /// Takes control again of a session whose connection to this client closed.
    ReclaimControl,
}

/// How to undo sending the question of a new turn.
#[derive(Debug)]
pub(crate) struct Start {
    /// Active leaf before the turn.
    pub(crate) leaf_id: Option<String>,
    /// Rewind the question used up.
    pub(crate) rewind: Option<Rewind>,
    /// Whether the user typed the question, so that it returns to the composer.
    pub(crate) typed: bool,
}

impl Outbox {
    pub(crate) fn push(&mut self, effect: SurfaceEffect) {
        self.effects.push(effect);
    }

    pub(crate) fn take_effects(&mut self) -> Vec<SurfaceEffect> {
        mem::take(&mut self.effects)
    }

    /// Sends `request` and returns its ticket.
    pub(crate) fn call(&mut self, request: Request, call: PendingCall) -> i32 {
        let ticket = self.next_ticket();
        self.calls.insert(ticket, call);
        self.push(SurfaceEffect::Call(CallEffect { ticket, request }));
        ticket
    }

    /// Sends `request` without awaiting its answer.
    pub(crate) fn send(&mut self, request: Request) {
        let ticket = self.next_ticket();
        self.push(SurfaceEffect::Call(CallEffect { ticket, request }));
    }

    /// The call `ticket` answers; `None` when its answer is no longer awaited.
    pub(crate) fn answered(&mut self, ticket: i32) -> Option<PendingCall> {
        self.calls.remove(&ticket)
    }

    pub(crate) fn awaits(&self, is_match: impl Fn(&PendingCall) -> bool) -> bool {
        self.calls.values().any(is_match)
    }

    pub(crate) fn drop_calls(&mut self) {
        self.calls.clear();
    }

    /// Drops every call except loads, whose answers then only tell who controls the session.
    pub(crate) fn abandon_loads(&mut self) {
        self.calls
            .retain(|_, call| matches!(call, PendingCall::Load | PendingCall::AbandonedLoad));
        for call in self.calls.values_mut() {
            *call = PendingCall::AbandonedLoad;
        }
    }

    /// Watches session `session_id` from `cursor`.
    pub(crate) fn watch(&mut self, session_id: &str, cursor: Cursor) -> Link {
        let ticket = self.next_ticket();
        self.push(SurfaceEffect::Watch(WatchEffect {
            ticket,
            request: WatchSessionRequest {
                session_id: session_id.to_owned(),
                after_seq: cursor.after_seq,
                epoch: cursor.epoch,
            },
        }));
        Link::Watching { ticket, cursor }
    }

    /// Waits `delay_ms` before watching from `resume`, or loading the messages without one.
    pub(crate) fn retry_after(&mut self, delay_ms: i64, resume: Option<Cursor>) -> Link {
        let ticket = self.next_ticket();
        self.push(SurfaceEffect::RetryAfter(RetryEffect { ticket, delay_ms }));
        Link::Retrying { ticket, resume }
    }

    fn next_ticket(&mut self) -> i32 {
        self.last_ticket += 1;
        self.last_ticket
    }
}
