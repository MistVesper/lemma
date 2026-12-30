use std::mem;

use lemma_session::{LoadedTree, SessionError, SessionLogWriter};

use crate::agent::run::Run;
use crate::agent::work::{self, Work};

/// What the session lock guards: whether the session is in memory and whether it is going away.
#[derive(Debug)]
pub(super) enum SessionState {
    /// Only the log holds the session.
    Unloaded,
    /// The session is in memory.
    Loaded(LoadedSession),
    /// Nobody can read or change the session any more. One in memory stays until its run has
    /// ended, so that the run can still save and publish how it does.
    Deleting(Option<LoadedSession>),
    /// The files of the session are gone.
    Deleted,
}

/// A session in memory, whose `log` keeps its file open.
#[derive(Debug)]
pub(super) struct LoadedSession {
    pub(super) tree: LoadedTree,
    pub(super) log: SessionLogWriter,
    pub(super) run: Option<Run>,
}

impl SessionState {
    /// The session in memory, whether or not it is being deleted.
    pub(super) fn in_memory(&mut self) -> Option<&mut LoadedSession> {
        match self {
            Self::Loaded(session) | Self::Deleting(Some(session)) => Some(session),
            Self::Unloaded | Self::Deleting(None) | Self::Deleted => None,
        }
    }

    /// Drops the session from memory, closing its log.
    pub(super) fn unload(&mut self) {
        match self {
            Self::Loaded(_) => *self = Self::Unloaded,
            Self::Deleting(session) => *session = None,
            Self::Unloaded | Self::Deleted => {}
        }
    }

    /// Refuses everything but the reports of the active run from now on.
    ///
    /// # Errors
    ///
    /// [`SessionError::NotFound`] when a deletion has begun before.
    pub(super) fn begin_deletion(&mut self) -> Result<(), SessionError> {
        self.ensure_present()?;
        let session = match mem::replace(self, Self::Deleting(None)) {
            Self::Loaded(session) => Some(session),
            Self::Unloaded | Self::Deleting(_) | Self::Deleted => None,
        };
        *self = Self::Deleting(session);
        Ok(())
    }

    /// # Errors
    ///
    /// [`SessionError::NotFound`] once a deletion has begun.
    pub(super) fn ensure_present(&self) -> Result<(), SessionError> {
        match self {
            Self::Unloaded | Self::Loaded(_) => Ok(()),
            Self::Deleting(_) | Self::Deleted => Err(SessionError::NotFound),
        }
    }
}

impl LoadedSession {
    pub(super) fn next_work(&self) -> Result<Option<Work>, SessionError> {
        work::next_work(&self.tree, self.run.as_ref())
    }
}
