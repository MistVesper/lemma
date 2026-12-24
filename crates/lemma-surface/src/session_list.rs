use std::cmp::Reverse;
use std::collections::HashMap;
use std::mem;

use lemma_core::wire::{Session, SessionListFrame, TurnOutcome};

use crate::listed_session::{ListedSession, SessionMarker};

/// The session list a client shows, kept up to date by the frames of a
/// [`WatchSessions`](lemma_core::wire::WatchRequest::WatchSessions) watch.
///
/// One list outlives the watches a client opens one after another, so that a run that ended
/// between two of them is still marked.
#[derive(Debug, Default)]
pub struct SessionList {
    sessions: HashMap<String, ListedSession>,
    open_session_id: Option<String>,
    has_loaded: bool,
}

impl SessionList {
    /// Creates the list before any frame has arrived.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Applies `frame` and returns the whole list, most recently updated first.
    ///
    /// A run that ends marks its session unless that session is open. Runs that had ended
    /// before the first frame mark nothing.
    pub fn apply(&mut self, frame: SessionListFrame) -> Vec<ListedSession> {
        let is_baseline = !mem::replace(&mut self.has_loaded, true);
        let mut replaced = if frame.reset {
            mem::take(&mut self.sessions)
        } else {
            HashMap::new()
        };
        for id in &frame.deleted {
            self.sessions.remove(id);
        }
        for session in frame.sessions {
            let known = replaced
                .remove(&session.id)
                .or_else(|| self.sessions.remove(&session.id));
            let is_seen = is_baseline || self.open_session_id.as_ref() == Some(&session.id);
            let marker = marker(known.as_ref(), &session, is_seen);
            self.sessions
                .insert(session.id.clone(), ListedSession { session, marker });
        }
        self.sorted()
    }

    /// Makes `open_session_id` the open session, or none, removes the mark its ended run left,
    /// and returns the whole list.
    pub fn select(&mut self, open_session_id: Option<String>) -> Vec<ListedSession> {
        if let Some(id) = &open_session_id
            && let Some(opened) = self.sessions.get_mut(id)
        {
            opened
                .marker
                .take_if(|marker| *marker != SessionMarker::Running);
        }
        self.open_session_id = open_session_id;
        self.sorted()
    }

    fn sorted(&self) -> Vec<ListedSession> {
        let mut sessions: Vec<&ListedSession> = self.sessions.values().collect();
        sessions.sort_unstable_by_key(|listed| {
            Reverse((listed.session.updated_at, listed.session.id.as_str()))
        });
        sessions.into_iter().cloned().collect()
    }
}

/// The mark of `session`, which was listed as `known` before; the user has `is_seen` whatever
/// ended.
fn marker(
    known: Option<&ListedSession>,
    session: &Session,
    is_seen: bool,
) -> Option<SessionMarker> {
    if session.active_message_id.is_some() {
        return Some(SessionMarker::Running);
    }
    if is_seen {
        return None;
    }
    let has_ended = known.is_none_or(|known| {
        known.marker == Some(SessionMarker::Running)
            || ended_at(&known.session) != ended_at(session)
    });
    match &session.last_run {
        Some(run) if has_ended => match run.outcome {
            TurnOutcome::Done => Some(SessionMarker::Finished),
            TurnOutcome::Error(_) => Some(SessionMarker::Failed),
            TurnOutcome::Aborted => None,
        },
        _ => known
            .and_then(|known| known.marker)
            .filter(|marker| *marker != SessionMarker::Running),
    }
}

fn ended_at(session: &Session) -> Option<i64> {
    session.last_run.as_ref().map(|run| run.ended_at)
}
