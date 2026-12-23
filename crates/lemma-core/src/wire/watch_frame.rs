use serde::{Deserialize, Serialize};

use crate::failure::Failure;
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
    /// Sessions whose status changed.
    WatchSessionStatuses(Vec<SessionStatus>),
}

/// Events of one session, merged since the previous frame.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SessionFrame {
    /// Events in ascending `seq` order.
    pub events: Vec<SessionEvent>,
    /// Current epoch of the session's events, at least 1; it changes when the session has left
    /// memory.
    pub epoch: i64,
    /// True when the client's cursor is stale, resumes inside omitted tool output, or trails by
    /// more than 4 MiB of tool output; the stream skips to the latest event and the client reloads
    /// the messages. Watching an idle session with nothing to replay yields one such frame, then
    /// ends.
    pub reset: bool,
    /// Outcome of the latest run; absent while one is active or when none has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_outcome: Option<TurnOutcome>,
}

/// Running state and latest outcome of one session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SessionStatus {
    /// Session the status belongs to.
    pub session_id: String,
    /// User message of the running turn; absent when the session is idle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_message_id: Option<String>,
    /// Outcome of the latest run; absent while one is active or when none has ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_outcome: Option<TurnOutcome>,
    /// When the status changed.
    pub updated_at: i64,
}

/// How a run ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
