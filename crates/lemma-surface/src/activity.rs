use crate::run::{Link, Run};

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
    /// The run waiting for `link`; `None` when that wait is over.
    pub(crate) fn run_linked(&mut self, link: Link) -> Option<&mut Run> {
        match self {
            Self::Running(run) if run.link == link => Some(run),
            Self::Running(_) | Self::Sending { .. } | Self::Idle => None,
        }
    }
}
