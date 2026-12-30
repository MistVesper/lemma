#![deny(clippy::wildcard_enum_match_arm)]

use lemma_core::{Failure, FailureReason};

use crate::activity::Activity;
use crate::client_failure::ClientFailure;
use crate::edit_availability::EditAvailability;
use crate::input_rejection::InputRejection;

use super::SessionSurface;

impl SessionSurface {
    pub(super) fn edit_availability(&self) -> EditAvailability {
        match self.ensure_free() {
            Ok(()) => EditAvailability::Available,
            Err(rejection) => EditAvailability::Blocked(rejection),
        }
    }

    /// # Errors
    ///
    /// Why the user cannot start a turn at another place or move the leaf.
    pub(super) fn ensure_free(&self) -> Result<(), InputRejection> {
        self.ensure_controlled()?;
        if matches!(self.activity, Activity::Running(_)) {
            return Err(InputRejection::RunActive);
        }
        if self.awaits_call() {
            return Err(InputRejection::AwaitingCall);
        }
        Ok(())
    }

    /// # Errors
    ///
    /// Why this client cannot change the session at all.
    pub(super) fn ensure_controlled(&self) -> Result<(), InputRejection> {
        if !self.lifecycle.is_ready() {
            return Err(InputRejection::NotLoaded);
        }
        if !self.is_active() {
            return Err(InputRejection::NotInControl);
        }
        Ok(())
    }

    /// Tells the user why the session did not take a change. The phase already shows that the
    /// messages are not loaded.
    pub(super) fn explain(&mut self, rejection: InputRejection) {
        match rejection {
            InputRejection::NotLoaded => {}
            InputRejection::NotInControl => {
                self.notify_refusal(FailureReason::SessionControlledElsewhere);
            }
            InputRejection::RunActive | InputRejection::AwaitingCall => {
                self.notify_refusal(FailureReason::SessionBusy);
            }
            InputRejection::UnknownMessage => self.notify_refusal(FailureReason::MessageNotFound),
        }
    }

    /// Tells the user that the session did not take an action, for `reason`.
    pub(super) fn notify_refusal(&mut self, reason: FailureReason) {
        self.notify(ClientFailure::Answered(Failure::new(reason, String::new())));
    }
}
