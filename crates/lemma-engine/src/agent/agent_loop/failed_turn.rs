use chrono::Utc;
use lemma_core::Adapter;
use lemma_exec::tool::ExecEnv;
use lemma_proto::lemma::v1::Failure;

use crate::agent::loop_error::LoopError;
use crate::agent::session_event::{SessionEventKind, TurnOutcome};
use crate::agent::slot_state::QueuedTurn;
use crate::failure_log;

use super::AgentLoop;

impl<E: ExecEnv, A: Adapter + 'static> AgentLoop<E, A> {
    pub(super) async fn fail_turn(&self, turn: &QueuedTurn<A>, err: &LoopError) {
        self.fail_step(turn, err.failure()).await;
    }

    /// Records `failure` as the reply that ends `turn`, keeping every record the turn already
    /// settled; a step that never reached the model ends the same way.
    pub(super) async fn fail_step(&self, turn: &QueuedTurn<A>, failure: Failure) {
        self.handle
            .close_failed_turn(
                &self.sessions,
                (turn.provider_id, &turn.model, turn.api_format),
                &failure,
            )
            .await;
        failure_log::log_turn(self.session_id, &failure);
        self.finish_turn(
            SessionEventKind::TurnError {
                failure: failure.clone(),
            },
            TurnOutcome::Error { failure },
            Utc::now(),
        );
    }
}
