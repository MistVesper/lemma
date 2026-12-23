use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::wire::reply::Reply;
use crate::wire::watch_frame::WatchFrame;

/// One JSON line the engine sends a web or desktop client, under the `id` of the call or watch
/// it answers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ServerFrame {
    /// Ends a call with its reply.
    Result {
        /// Number of the call.
        id: i64,
        /// Reply to the call.
        result: Box<Reply>,
    },
    /// Answers the start of a watch or one pull.
    Batch {
        /// Number of the watch.
        id: i64,
        /// The batch.
        batch: WatchFrame,
    },
    /// Ends a watch with nothing left to deliver.
    End {
        /// Number of the watch.
        id: i64,
        /// Always `true`.
        #[cfg_attr(feature = "ts", ts(type = "true"))]
        end: bool,
    },
    /// Ends a call or a watch with a failure.
    Error {
        /// Number of the call or watch.
        id: i64,
        /// Why it failed.
        error: Failure,
    },
}
