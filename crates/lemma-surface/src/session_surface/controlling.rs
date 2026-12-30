#![deny(clippy::wildcard_enum_match_arm)]

use std::mem;

use lemma_core::FailureReason;
use lemma_core::wire::{
    ReleaseControlRequest, Request, Session, SessionControl, TakeControlRequest,
};

use crate::client_failure::ClientFailure;
use crate::composer_control::ComposerControl;
use crate::outbox::PendingCall;
use crate::surface_effect::SurfaceEffect;
use crate::touched::Touched;

use super::SessionSurface;
use super::lifecycle::Lifecycle;

/// What the last row of the session list asks of the loaded messages.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Follow {
    /// They are up to date.
    #[default]
    Nothing,
    /// They may lack a turn or another leaf.
    Compare,
    /// One of them changed in place, as a label does: while this client only observes, the engine
    /// sent the row of the idle session again unchanged.
    Reload,
}

impl SessionSurface {
    /// Takes in a new row of the session list. Until the messages are loaded it tells only where
    /// the session stands; the reply of the load tells who controls it.
    pub(super) fn listed(&mut self, session: Session) -> Touched {
        if session.id != self.session_id {
            return Touched::NOTHING;
        }
        let had_rewind = self.lifecycle.is_rewinding();
        self.remember(&session);
        if self.lifecycle.is_ready() {
            self.control_reported(session.control, session.draft);
        }
        if had_rewind {
            Touched::ALL
        } else {
            Touched::NOTHING
        }
    }

    /// Loads the messages again when the list tells of a turn or an edit they lack. A watched
    /// run brings its own changes, so this waits until the session is idle.
    pub(super) fn follow_listed(&mut self) {
        if self.follow == Follow::Nothing || !self.is_settled() {
            return;
        }
        let follow = mem::take(&mut self.follow);
        let tree = &self.transcript.tree;
        let is_behind = self.last_row.as_ref().is_some_and(|listed| {
            follow == Follow::Reload
                || match &listed.active_message_id {
                    Some(message_id) => tree.find(message_id).is_none(),
                    None => listed.leaf_id.as_deref() != tree.leaf_id(),
                }
        });
        if is_behind {
            self.list_messages();
        }
    }

    pub(super) fn take_control(&mut self) {
        if !self.lifecycle.is_ready() || self.control != ComposerControl::Observing {
            return;
        }
        self.control = ComposerControl::TakingControl;
        let request = TakeControlRequest {
            session_id: self.session_id.clone(),
        };
        self.outbox
            .call(Request::TakeControl(request), PendingCall::TakeControl);
    }

    /// Unlocks the composer, or observes again when yet another client was faster. The list may
    /// have unlocked it already; the composer then belongs to the user.
    pub(super) fn control_answered(&mut self, session: Session) {
        if self.control == ComposerControl::TakingControl {
            self.control = ComposerControl::Observing;
            self.remember(&session);
            self.control_reported(session.control, session.draft);
        }
    }

    pub(super) fn control_refused(&mut self, failure: ClientFailure) {
        if self.control == ComposerControl::TakingControl {
            self.control = ComposerControl::Observing;
            self.notify(failure);
        }
    }

    /// Settles who controls the session. The composer shows the stored `draft` whenever this
    /// client is not the one that wrote it; while it stays in control, every change the list
    /// tells of is its own.
    ///
    /// A session this client controls becomes free when its connection to the engine closes.
    /// The composer may then hold text typed offline, which is newer than `draft`, so the
    /// client keeps the composer and takes control again.
    pub(super) fn control_reported(&mut self, control: SessionControl, draft: String) {
        match control {
            SessionControl::Yours if self.is_active() => self.follow = Follow::Nothing,
            SessionControl::Yours => {
                self.mirror(draft);
                self.control = ComposerControl::Active;
            }
            SessionControl::Free if self.is_active() => self.reclaim_control(),
            SessionControl::Free => self.mirror(draft),
            SessionControl::Elsewhere => self.yield_control(draft),
        }
    }

    /// Settles who controls the session after [`Self::reclaim_control`].
    pub(super) fn control_reclaimed(&mut self, session: Session) {
        self.remember(&session);
        match session.control {
            SessionControl::Yours => self.control_reported(session.control, session.draft),
            SessionControl::Free | SessionControl::Elsewhere => self.yield_control(session.draft),
        }
    }

    /// Takes control again without locking the composer. A failed call changes nothing: the
    /// next row that reports the session free repeats it.
    fn reclaim_control(&mut self) {
        let is_reclaiming = self
            .outbox
            .awaits(|call| matches!(call, PendingCall::ReclaimControl));
        if !is_reclaiming {
            let request = TakeControlRequest {
                session_id: self.session_id.clone(),
            };
            self.outbox
                .call(Request::TakeControl(request), PendingCall::ReclaimControl);
        }
    }

    /// Leaves the composer to the client that wrote `draft`.
    fn yield_control(&mut self, draft: String) {
        if self.is_active() {
            self.observe();
        }
        self.mirror(draft);
        self.refuse_held();
    }

    /// Shows `draft` in the locked composer unless it already does.
    pub(super) fn mirror(&mut self, draft: String) {
        if self.mirrored.as_ref() != Some(&draft) {
            self.outbox.push(SurfaceEffect::ReplaceDraft(draft.clone()));
            self.mirrored = Some(draft);
        }
    }

    /// Observes from here on, because the engine refused a change of a session another client
    /// controls; the row with the draft of that client is on its way.
    pub(super) fn lose_control(&mut self) {
        if self.is_active() {
            self.observe();
            self.follow = self.follow.max(Follow::Compare);
        }
    }

    /// Frees the session.
    pub(super) fn release_control(&mut self) {
        let request = ReleaseControlRequest {
            session_id: self.session_id.clone(),
        };
        self.outbox.send(Request::ReleaseControl(request));
    }

    /// Frees the session when the first load gave this client control after the surface was
    /// closed. A surface that is loading again wants to keep it.
    pub(super) fn load_abandoned(&mut self, control: SessionControl) {
        let is_closed = matches!(self.lifecycle, Lifecycle::Opening) && !self.is_loading();
        if is_closed && control == SessionControl::Yours {
            self.outbox.drop_calls();
            self.release_control();
        }
    }

    pub(super) fn forget_control(&mut self) {
        self.control = ComposerControl::Active;
        self.last_row = None;
        self.follow = Follow::Nothing;
    }

    pub(super) fn is_active(&self) -> bool {
        self.control == ComposerControl::Active
    }

    fn observe(&mut self) {
        self.control = ComposerControl::Observing;
        self.mirrored = None;
        self.drop_rewind();
    }

    /// Selects the leaf from before a pending rewind, whose draft the composer no longer shows.
    pub(super) fn drop_rewind(&mut self) {
        if let Some(rewind) = self.lifecycle.take_rewind() {
            self.transcript.tree.select(rewind.leaf_id.as_deref());
        }
    }

    /// Returns held messages, which this client may no longer send, and says why.
    fn refuse_held(&mut self) {
        if !self.held.is_empty() {
            self.return_held(None);
            self.notify_refusal(FailureReason::SessionControlledElsewhere);
        }
    }

    fn remember(&mut self, session: &Session) {
        let is_edited = !self.is_active()
            && session.active_message_id.is_none()
            && self.last_row.as_ref() == Some(session);
        self.last_row = Some(session.clone());
        let follow = if is_edited {
            Follow::Reload
        } else {
            Follow::Compare
        };
        self.follow = self.follow.max(follow);
    }
}
