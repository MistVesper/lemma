use serde::{Deserialize, Serialize};

use crate::wire::request::Request;
use crate::wire::watch_request::WatchRequest;

/// One JSON line a web or desktop client sends. The client numbers its calls and watches, and
/// every later frame of one carries its `id`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub enum ClientFrame {
    /// Starts a call.
    Call {
        /// Number of the call.
        id: i64,
        /// Operation and parameters, as `method` and `params` of the frame.
        #[serde(flatten)]
        request: Request,
    },
    /// Starts a watch and asks for its first batch.
    Watch {
        /// Number of the watch.
        id: i64,
        /// Operation and parameters, as `method` and `params` of the frame.
        #[serde(flatten)]
        request: WatchRequest,
    },
    /// Asks for the next batch of a watch.
    Pull {
        /// Number of the watch.
        id: i64,
        /// Always `true`.
        #[cfg_attr(feature = "ts", ts(type = "true"))]
        pull: bool,
    },
    /// Cancels a call or a watch.
    Cancel {
        /// Number of the call or watch.
        id: i64,
        /// Always `true`.
        #[cfg_attr(feature = "ts", ts(type = "true"))]
        cancel: bool,
    },
}
