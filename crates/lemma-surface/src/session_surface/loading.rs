#![deny(clippy::wildcard_enum_match_arm)]

use std::mem;

use lemma_core::wire::{ListMessagesReply, ListMessagesRequest, Request};

use crate::activity::Activity;
use crate::client_failure::ClientFailure;
use crate::composer_control::ComposerControl;
use crate::outbox::PendingCall;
use crate::run::{Cursor, Link};
use crate::surface_effect::SurfaceEffect;

use super::SessionSurface;
use super::lifecycle::Lifecycle;

impl SessionSurface {
    pub(super) fn load(&mut self) {
        if self.is_loading() || !matches!(self.activity, Activity::Idle) {
            return;
        }
        match self.lifecycle {
            Lifecycle::Opening | Lifecycle::Ready { .. } | Lifecycle::Retrying => {}
            Lifecycle::LoadFailed(_) => self.lifecycle = Lifecycle::Retrying,
        }
        self.list_messages();
    }

    /// Whether a load is on its way.
    pub(super) fn is_loading(&self) -> bool {
        self.outbox.awaits(|call| matches!(call, PendingCall::Load))
    }

    pub(super) fn list_messages(&mut self) {
        let request = ListMessagesRequest {
            session_id: self.session_id.clone(),
        };
        self.outbox
            .call(Request::ListMessages(request), PendingCall::Load);
    }

    /// Shows the loaded messages and watches the active run, if any, from its first event.
    ///
    /// Only the first load settles who controls the session: a later reply may have been read
    /// before a change of control the session list has already told of.
    pub(super) fn loaded(&mut self, snapshot: ListMessagesReply) {
        let is_running = snapshot.active_message_id.is_some();
        let rewind = match mem::replace(&mut self.lifecycle, Lifecycle::Ready { rewind: None }) {
            Lifecycle::Opening | Lifecycle::LoadFailed(_) | Lifecycle::Retrying => {
                self.control_reported(snapshot.control, snapshot.draft);
                None
            }
            Lifecycle::Ready { rewind } => {
                if !self.is_active() {
                    self.mirror(snapshot.draft);
                }
                rewind
            }
        };
        self.transcript.drop_remains();
        self.transcript
            .tree
            .replace(snapshot.messages, snapshot.leaf_id.as_deref());
        self.turns.forget_positions();
        match &mut self.activity {
            Activity::Running(run) if is_running => {
                run.restart(self.outbox.watch(&self.session_id, Cursor::default()));
            }
            Activity::Running(run) => {
                let successor = run.successor.take();
                self.finish_run(successor);
            }
            Activity::Idle | Activity::Sending { .. } if is_running => self.begin_run(),
            Activity::Idle | Activity::Sending { .. } => {
                if let Some(rewind) = rewind {
                    self.resume_rewind(rewind);
                }
            }
        }
    }

    /// Retries like a broken watch during a run. Otherwise reports the failure and drops a
    /// pending rewind, whose question may be gone.
    pub(super) fn load_failed(&mut self, failure: ClientFailure) {
        if matches!(self.activity, Activity::Running(_)) {
            self.recover_run(failure);
            return;
        }
        self.drop_rewind();
        self.lifecycle = Lifecycle::LoadFailed(failure);
        self.return_held(None);
    }

    pub(super) fn close(&mut self) {
        self.cancel_rewind();
        self.return_held(None);
        if let Activity::Running(run) = mem::replace(&mut self.activity, Activity::Idle)
            && let Link::Watching { ticket, .. } = run.link
        {
            self.outbox.push(SurfaceEffect::StopWatch(ticket));
        }
        let may_hold_control = match self.lifecycle {
            Lifecycle::Opening => self.is_loading(),
            Lifecycle::Ready { .. } | Lifecycle::LoadFailed(_) | Lifecycle::Retrying => {
                self.control != ComposerControl::Observing
            }
        };
        self.outbox.drop_calls();
        if may_hold_control {
            self.release_control();
        }
        self.forget_control();
        self.inspection = None;
        self.lifecycle = Lifecycle::Opening;
        self.transcript.drop_remains();
        self.transcript.tree.replace(Vec::new(), None);
        self.turns.forget_positions();
    }
}
