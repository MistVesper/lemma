use chrono::{Local, Utc};
use lemma_core::Failure;
use uuid::Uuid;

use crate::agent::session_event::SessionEventKind;
use crate::agent::transition::{self, Input};
use crate::agent::work::Work;

use super::SessionHandle;
use super::abort_outcome::AbortOutcome;
use super::session_state::{LoadedSession, SessionState};
use super::settle_error::SettleError;

impl SessionHandle {
    /// The first work of the run that has just started.
    pub(crate) async fn first_work(&self) -> Result<Option<Work>, SettleError> {
        let mut state = self.state.lock().await;
        let session = state.in_memory().ok_or(SettleError::NoActiveRun)?;
        Ok(session.next_work()?)
    }

    /// Applies what the active run reports and returns its next work, or `None` once it has
    /// ended. Both happen under one lock, so that a run started right after belongs to its own
    /// task alone.
    pub(crate) async fn settle(&self, input: Input) -> Result<Option<Work>, SettleError> {
        let mut state = self.state.lock().await;
        let session = state.in_memory().ok_or(SettleError::NoActiveRun)?;
        self.apply(session, input).await?;
        Ok(session.next_work()?)
    }

    /// Ends the active run with `failure`. When the closing records cannot be saved either,
    /// the session leaves memory, so that its next load closes the turn.
    pub(crate) async fn fail(&self, failure: Failure) {
        let mut state = self.state.lock().await;
        let applied = match state.in_memory() {
            Some(session) => self.apply(session, Input::Failed(failure)).await,
            None => Err(SettleError::NoActiveRun),
        };
        let session_id = self.session_id;
        match applied {
            Ok(()) => {}
            Err(SettleError::NoActiveRun) => {
                tracing::warn!(%session_id, "a run failed after it had ended");
            }
            Err(SettleError::Session(err)) => {
                tracing::warn!(%session_id, error = %err, "failed turn left open");
                state.unload();
            }
        }
    }

    /// Cancels the work in flight of the active run, if any, and empties its queue.
    pub(crate) async fn abort(&self) -> AbortOutcome {
        self.abort_run(&mut *self.state.lock().await)
    }

    pub(super) fn abort_run(&self, state: &mut SessionState) -> AbortOutcome {
        let Some(session) = state.in_memory() else {
            return AbortOutcome::NoActiveRun;
        };
        let Some(run) = &session.run else {
            return AbortOutcome::NoActiveRun;
        };
        run.cancel.cancel();
        let change = transition::abort(run, Utc::now());
        self.publish(session, change);
        AbortOutcome::Applied
    }

    /// Applies `input` to the active run. A failed run ends even when its closing records
    /// cannot be saved.
    async fn apply(&self, session: &mut LoadedSession, input: Input) -> Result<(), SettleError> {
        let run = session.run.as_ref().ok_or(SettleError::NoActiveRun)?;
        let failed = matches!(input, Input::Failed(_));
        let now = Local::now().fixed_offset();
        let mut change = transition::settle(&session.tree, run, input, now, Uuid::new_v4);
        let saved = self.save_messages(session, &change.messages).await;
        if saved.is_err() {
            let settled = |kind: &_| matches!(kind, SessionEventKind::MessageSettled { .. });
            change.events.retain(|(_, kind)| !settled(kind));
        }
        if saved.is_ok() || failed {
            self.publish(session, change);
        }
        Ok(saved?)
    }
}
