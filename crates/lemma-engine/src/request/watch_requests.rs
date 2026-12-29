use futures::StreamExt;
use lemma_core::Failure;
use lemma_core::wire::{
    SessionFrame, SessionListFrame, WatchFrame, WatchRequest, WatchSessionRequest,
};

use crate::projection;
use crate::request::request_failure::{from_agent, internal, parse_id};
use crate::watch::Watch;

use super::RequestHandler;

impl RequestHandler {
    /// A watch delivering the [`WatchFrame`] variant `request` has.
    ///
    /// # Errors
    ///
    /// The [`Failure`] clients show; internal failures are also logged.
    pub(crate) fn watch(&self, request: WatchRequest) -> Result<Watch, Failure> {
        match request {
            WatchRequest::WatchSession(request) => self
                .watch_session(request)
                .map(|watch| watch.map(WatchFrame::WatchSession)),
            WatchRequest::WatchSessions => Ok(self.watch_sessions().map(WatchFrame::WatchSessions)),
        }
    }

    /// A watch of the events of the session `request` names.
    ///
    /// # Errors
    ///
    /// Same as [`Self::watch`].
    pub(crate) fn watch_session(
        &self,
        request: WatchSessionRequest,
    ) -> Result<Watch<SessionFrame>, Failure> {
        let WatchSessionRequest {
            session_id,
            after_seq,
            epoch,
        } = request;
        let id = parse_id(&session_id)?;
        let after_seq = parse_cursor("after_seq", after_seq)?;
        let epoch = parse_cursor("epoch", epoch)?;
        let frames = self
            .agent
            .watch_session_frames(id, after_seq, epoch)
            .map_err(from_agent)?;
        Ok(Watch::new(frames.map(projection::session_frame)))
    }

    /// A watch of the session list.
    pub(crate) fn watch_sessions(&self) -> Watch<SessionListFrame> {
        let caller = self.caller;
        let changes = self.agent.watch_sessions();
        Watch::new(changes.map(move |change| projection::session_list_frame(change, caller)))
    }
}

fn parse_cursor(name: &str, value: i64) -> Result<u64, Failure> {
    u64::try_from(value).map_err(|_| internal(format!("invalid {name} `{value}`")))
}
