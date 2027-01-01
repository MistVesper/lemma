use std::time::Duration;

use thiserror::Error;
use tokio::time::Instant;

const REFRESH_INTERVAL: Duration = Duration::from_secs(2 * 60 * 60);
const COOLDOWN: Duration = Duration::from_secs(10 * 60);

/// Stage of the background refresh of the model catalog.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Refresh {
    Idle,
    Running { attempt: u64 },
    CoolingDown { until: Instant },
    Closed,
}

/// How an attempt that ran to its end went.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AttemptOutcome {
    Succeeded,
    Failed { at: Instant },
}

/// Why [`Refresh`] rejected a transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub(crate) enum RefreshRejection {
    #[error("attempt {attempt} is running")]
    AlreadyRunning { attempt: u64 },
    #[error("cooling down after a failed attempt")]
    CoolingDown { until: Instant },
    #[error("attempt {attempt} is not the running one")]
    Stale { attempt: u64 },
    #[error("the catalog is closed")]
    Closed,
}

impl Refresh {
    /// Starts `attempt` at `now`, unless one is running or a failed one ended less than ten
    /// minutes ago.
    pub(crate) fn begin(self, attempt: u64, now: Instant) -> Result<Self, RefreshRejection> {
        match self {
            Self::CoolingDown { until } if now < until => {
                Err(RefreshRejection::CoolingDown { until })
            }
            Self::Idle | Self::CoolingDown { .. } => Ok(Self::Running { attempt }),
            Self::Running { attempt } => Err(RefreshRejection::AlreadyRunning { attempt }),
            Self::Closed => Err(RefreshRejection::Closed),
        }
    }

    /// Ends `attempt`, whose result counts only while it is the running one.
    pub(crate) fn settle(
        self,
        attempt: u64,
        outcome: AttemptOutcome,
    ) -> Result<Self, RefreshRejection> {
        match self {
            Self::Running { attempt: running } if running == attempt => Ok(match outcome {
                AttemptOutcome::Succeeded => Self::Idle,
                AttemptOutcome::Failed { at } => Self::CoolingDown {
                    until: at + COOLDOWN,
                },
            }),
            Self::Idle | Self::Running { .. } | Self::CoolingDown { .. } => {
                Err(RefreshRejection::Stale { attempt })
            }
            Self::Closed => Err(RefreshRejection::Closed),
        }
    }

    /// When to start the next attempt, seen from `now`: at the end of a cooldown, and two hours
    /// later otherwise.
    pub(crate) fn next_attempt(self, now: Instant) -> Instant {
        match self {
            Self::CoolingDown { until } => until,
            Self::Idle | Self::Running { .. } | Self::Closed => now + REFRESH_INTERVAL,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::time::Instant;

    use super::{AttemptOutcome, COOLDOWN, Refresh, RefreshRejection};

    #[test]
    fn a_failed_attempt_blocks_the_next_one_for_ten_minutes() -> Result<(), RefreshRejection> {
        let failed_at = Instant::now();
        let until = failed_at + Duration::from_secs(600);

        let cooling = Refresh::Idle
            .begin(1, failed_at)?
            .settle(1, AttemptOutcome::Failed { at: failed_at })?;

        assert_eq!(
            cooling.begin(2, until - Duration::from_secs(1)),
            Err(RefreshRejection::CoolingDown { until })
        );
        assert_eq!(cooling.begin(2, until)?, Refresh::Running { attempt: 2 });
        Ok(())
    }

    #[test]
    fn only_the_running_attempt_settles() -> Result<(), RefreshRejection> {
        let now = Instant::now();
        let running = Refresh::Idle.begin(2, now)?;

        assert_eq!(
            running.begin(3, now),
            Err(RefreshRejection::AlreadyRunning { attempt: 2 })
        );
        for state in [
            running,
            Refresh::Idle,
            Refresh::CoolingDown {
                until: now + COOLDOWN,
            },
        ] {
            assert_eq!(
                state.settle(1, AttemptOutcome::Succeeded),
                Err(RefreshRejection::Stale { attempt: 1 }),
                "{state:?}"
            );
        }
        assert_eq!(running.settle(2, AttemptOutcome::Succeeded)?, Refresh::Idle);
        Ok(())
    }

    #[test]
    fn a_closed_refresh_neither_starts_nor_settles() {
        assert_eq!(
            Refresh::Closed.begin(1, Instant::now()),
            Err(RefreshRejection::Closed)
        );
        assert_eq!(
            Refresh::Closed.settle(1, AttemptOutcome::Succeeded),
            Err(RefreshRejection::Closed)
        );
    }
}
