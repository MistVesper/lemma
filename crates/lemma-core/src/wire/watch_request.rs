use serde::{Deserialize, Serialize};

/// A call answered by a stream of [`WatchFrame`](crate::wire::WatchFrame)s of the same name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum WatchRequest {
    /// Streams the events of a session's active or latest run.
    WatchSession(WatchSessionRequest),
    /// Streams the running state and outcome of every session, starting with a full snapshot.
    WatchSessionStatuses,
}

/// Parameters of [`WatchRequest::WatchSession`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct WatchSessionRequest {
    /// Session to watch.
    pub session_id: String,
    /// Last sequence number the client processed. 0 replays the active run from its start, or the
    /// latest run while no watcher that received its events has left.
    pub after_seq: i64,
    /// Epoch `after_seq` belongs to; 0 skips the epoch check.
    pub epoch: i64,
}
