/// What an abort found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AbortOutcome {
    /// The session is idle, so there is nothing to abort.
    NoActiveRun,
    /// The work in flight is cancelled and the queue is empty.
    Applied,
}
