use lemma_core::wire::{Request, WatchSessionRequest};
use serde::{Deserialize, Serialize};

use crate::client_failure::ClientFailure;

/// Something the client does for the surface, in the order given.
///
/// Tickets count up from 1 over the life of a surface and are never reused. The client reports
/// the result of a call, watch, or delay under its ticket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SurfaceEffect {
    /// Send a request; answer with [`SurfaceInput::CallReplied`](crate::SurfaceInput::CallReplied)
    /// or [`SurfaceInput::CallFailed`](crate::SurfaceInput::CallFailed).
    Call(CallEffect),
    /// Watch the session; answer with
    /// [`SurfaceInput::FrameArrived`](crate::SurfaceInput::FrameArrived) per frame and one
    /// [`SurfaceInput::WatchEnded`](crate::SurfaceInput::WatchEnded) or
    /// [`SurfaceInput::WatchFailed`](crate::SurfaceInput::WatchFailed).
    Watch(WatchEffect),
    /// Cancel the watch with this ticket.
    StopWatch(i32),
    /// Wait, then answer with [`SurfaceInput::RetryElapsed`](crate::SurfaceInput::RetryElapsed).
    RetryAfter(RetryEffect),
    /// Replace the composer text.
    ReplaceDraft(String),
    /// Put unsent text back into the composer unless the user has typed something since.
    RestoreDraft(String),
    /// Tell the user about a failed action.
    Notify(ClientFailure),
}

/// A request to send.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct CallEffect {
    /// Ticket of the call.
    pub ticket: i32,
    /// Request to send.
    pub request: Request,
}

/// A watch to open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct WatchEffect {
    /// Ticket of the watch.
    pub ticket: i32,
    /// Session to watch and the cursor to resume from.
    pub request: WatchSessionRequest,
}

/// A delay to wait.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct RetryEffect {
    /// Ticket of the delay.
    pub ticket: i32,
    /// Milliseconds to wait.
    pub delay_ms: i64,
}
