use crate::run::{Cursor, Link, Run};

/// What the session does on the engine.
#[derive(Debug)]
pub(crate) enum Activity {
    Idle,
    /// The question of a new turn is on its way.
    Sending {
        /// Whether the user stopped the turn before it started.
        stop_requested: bool,
    },
    Running(Run),
}

impl Activity {
    /// The run that watch `ticket` follows with the position it has reached; `None` once the run
    /// follows another one.
    pub(crate) fn run_watching(&mut self, ticket: i32) -> Option<(&mut Run, Cursor)> {
        let Self::Running(run) = self else {
            return None;
        };
        match run.link {
            Link::Watching {
                ticket: current,
                cursor,
            } if current == ticket => Some((run, cursor)),
            Link::Watching { .. } | Link::Retrying { .. } | Link::Reloading => None,
        }
    }

    /// The run that waits for delay `ticket` with the position it resumes from; `None` when that
    /// wait is over.
    pub(crate) fn run_retrying(&mut self, ticket: i32) -> Option<(&mut Run, Option<Cursor>)> {
        let Self::Running(run) = self else {
            return None;
        };
        match run.link {
            Link::Retrying {
                ticket: current,
                resume,
            } if current == ticket => Some((run, resume)),
            Link::Retrying { .. } | Link::Watching { .. } | Link::Reloading => None,
        }
    }
}
