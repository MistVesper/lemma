const INTERRUPTED_TURN_ERROR: &str =
    "reply interrupted: the engine stopped before the turn finished";

/// Outcome recorded for the assistant reply that closes a turn left open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TurnClosure {
    /// The user cancelled the turn.
    Aborted,
    /// The turn ended with this error message.
    Failed { error: String },
}

impl TurnClosure {
    /// Closure for a turn an engine exit left unfinished.
    pub(crate) fn interrupted() -> Self {
        Self::Failed {
            error: INTERRUPTED_TURN_ERROR.to_owned(),
        }
    }
}
