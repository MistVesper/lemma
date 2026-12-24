use std::mem;

use lemma_core::wire::{ListMessagesReply, ListMessagesRequest, Request};

use crate::activity::Activity;
use crate::client_failure::ClientFailure;
use crate::outbox::PendingCall;
use crate::run::{Cursor, Link};
use crate::surface_effect::SurfaceEffect;
use crate::surface_status::SurfacePhase;

use super::SessionSurface;

impl SessionSurface {
    pub(super) fn load(&mut self) {
        let is_loading = self.outbox.awaits(|call| matches!(call, PendingCall::Load));
        if is_loading || !matches!(self.activity, Activity::Idle) {
            return;
        }
        if self.phase != SurfacePhase::Ready {
            self.phase = SurfacePhase::Loading;
        }
        self.list_messages();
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
        if self.phase != SurfacePhase::Ready {
            self.control_reported(snapshot.control, snapshot.draft);
        } else if !self.is_active() {
            self.mirror(snapshot.draft);
        }
        self.phase = SurfacePhase::Ready;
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
            Activity::Idle | Activity::Sending { .. } if is_running => {
                self.rewind = None;
                self.begin_run();
            }
            Activity::Idle | Activity::Sending { .. } => self.resume_rewind(),
        }
    }

    /// Retries like a broken watch during a run, and reports the failure otherwise.
    pub(super) fn load_failed(&mut self, failure: ClientFailure) {
        if matches!(self.activity, Activity::Running(_)) {
            self.recover_run(failure);
            return;
        }
        self.phase = SurfacePhase::LoadFailed(failure);
        self.return_held(None);
    }

    pub(super) fn close(&mut self) {
        self.cancel_rewind();
        self.return_held(None);
        if let Activity::Running(run) = mem::replace(&mut self.activity, Activity::Idle)
            && let Link::Watching(ticket) = run.link
        {
            self.outbox.push(SurfaceEffect::StopWatch(ticket));
        }
        self.outbox.drop_calls();
        self.release_control();
        self.inspection = None;
        self.phase = SurfacePhase::Loading;
        self.transcript.drop_remains();
        self.transcript.tree.replace(Vec::new(), None);
        self.turns.forget_positions();
    }
}
