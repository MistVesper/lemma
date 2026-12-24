use serde::{Deserialize, Serialize};

/// Whether the user can write in the composer and change the open session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ComposerControl {
    /// This client controls the session.
    Active,
    /// This client does not control the session: the composer is locked and shows the stored
    /// draft until [`SurfaceInput::TakeControl`](crate::SurfaceInput::TakeControl).
    Observing,
    /// This client has asked for control; the composer is still locked.
    TakingControl,
}
