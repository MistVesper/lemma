use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::wire::session::Session;
use crate::wire::session_event::SessionEvent;

/// One batch a watch delivers for the [`WatchRequest`](crate::wire::WatchRequest) variant of the
/// same name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum WatchFrame {
    /// New events of the watched session.
    WatchSession(SessionFrame),
    /// Changes of the session list.
    WatchSessions(SessionListFrame),
}

/// One batch of a watched session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SessionFrame {
    /// Events merged since the previous frame.
    Events(SessionEvents),
    /// The client's cursor is stale, resumes inside omitted tool output, or trails by more than
    /// 4 MiB of tool output; the stream skips to the latest event and the client reloads the
    /// messages. Watching an idle session with nothing to replay yields one such frame, then
    /// ends.
    Reset(SessionReset),
}

/// Events of one session, merged since the previous frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SessionEvents {
    /// Current epoch of the session's events, at least 1; it changes when the session has left
    /// memory.
    pub epoch: i64,
    /// Events in ascending `seq` order.
    pub events: Vec<SessionEvent>,
}

/// A skip to the latest event of one session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SessionReset {
    /// Current epoch of the session's events, at least 1.
    pub epoch: i64,
}

/// Sessions that changed since the previous frame, merged per session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SessionListFrame {
    /// True in the first frame of a watch, whose `sessions` are the complete list.
    pub reset: bool,
    /// Created and changed sessions, most recently updated first. A session that equals its
    /// previous row has a message that changed in place, as a label does.
    pub sessions: Vec<Session>,
    /// Ids of the sessions deleted since the previous frame.
    pub deleted: Vec<String>,
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum TurnOutcome {
    /// The run completed.
    Done,
    /// The run was cancelled.
    Aborted,
    /// The run failed.
    Error(Failure),
}
