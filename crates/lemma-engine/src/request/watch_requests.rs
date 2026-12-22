use futures::StreamExt;
use lemma_core::wire::{WatchFrame, WatchRequest, WatchSessionRequest};
use lemma_core::{Connector, Failure};

use crate::projection;
use crate::request::request_failure::{from_agent, internal, parse_id};
use crate::watch::Watch;

use super::RequestHandler;

impl<C: Connector> RequestHandler<C> {
    /// A watch delivering the [`WatchFrame`] variant `request` has.
    ///
    /// # Errors
    ///
    /// The [`Failure`] clients show; internal failures are also logged.
    pub(crate) fn watch(&self, request: WatchRequest) -> Result<Watch, Failure> {
        match request {
            WatchRequest::WatchSession(request) => self.watch_session(&request),
            WatchRequest::WatchSessionStatuses => Ok(self.watch_session_statuses()),
        }
    }

    fn watch_session(&self, request: &WatchSessionRequest) -> Result<Watch, Failure> {
        let id = parse_id(&request.session_id)?;
        let after_seq = parse_cursor("after_seq", request.after_seq)?;
        let epoch = parse_cursor("epoch", request.epoch)?;
        let frames = self
            .agent
            .watch_session_frames(id, after_seq, epoch)
            .map_err(from_agent)?;
        Ok(Watch::new(frames.map(|frame| {
            WatchFrame::WatchSession(projection::session_frame(frame))
        })))
    }

    fn watch_session_statuses(&self) -> Watch {
        let statuses = self.agent.watch_session_statuses();
        Watch::new(statuses.map(|changed| {
            let changed = changed.into_iter().map(projection::session_status);
            WatchFrame::WatchSessionStatuses(changed.collect())
        }))
    }
}

fn parse_cursor(name: &str, value: i64) -> Result<u64, Failure> {
    u64::try_from(value).map_err(|_| internal(format!("invalid {name} `{value}`")))
}
