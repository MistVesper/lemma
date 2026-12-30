use serde::{Deserialize, Serialize};

/// Why the session did not take a user action that changes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum InputRejection {
    /// The messages are not loaded.
    NotLoaded,
    /// This client does not control the session.
    NotInControl,
    /// A turn is running.
    RunActive,
    /// A call on its way decides which messages the session has or which leaf is active.
    AwaitingCall,
    /// The session has no such message, or a question was asked for and the message is none.
    UnknownMessage,
}
