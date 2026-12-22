use lemma_core::{Failure, FailureReason};

const INTERRUPTED_DETAIL: &str = "the engine stopped before the turn finished";

/// Outcome recorded for the assistant reply that closes a turn left open.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum TurnClosure {
    /// The user cancelled the turn.
    Aborted,
    /// The turn ended with this failure.
    Failed { failure: Failure },
}

impl TurnClosure {
    /// Closure for a turn an engine exit left unfinished.
    pub(crate) fn interrupted() -> Self {
        Self::Failed {
            failure: Failure::new(
                FailureReason::ReplyInterrupted,
                INTERRUPTED_DETAIL.to_owned(),
            ),
        }
    }
}
