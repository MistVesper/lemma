use serde::{Deserialize, Serialize};

use crate::model_param::{TurnParams, WebSearchMode};

/// A user message with the settings of its turn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SendInputRequest {
    /// Session to send to.
    pub session_id: String,
    /// Message text.
    pub content: String,
    /// Provider that answers.
    pub provider_id: String,
    /// Model id on that provider.
    pub model: String,
    /// What to do while a turn is running.
    pub delivery: InputDelivery,
    /// Where a turn started on an idle session appends the message.
    pub branch: BranchTarget,
    /// Web search of the turn.
    pub web_search_mode: WebSearchMode,
    /// Request parameters of the turn.
    pub params: TurnParams,
}

/// How a message relates to a running turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum InputDelivery {
    /// Starts a turn, or fails while one is running.
    Start,
    /// Interrupts the running turn after its current tool call or step, or starts one when idle.
    Steer,
    /// Runs after the running turn, or starts one when idle.
    FollowUp,
}

/// Message a new turn is appended under.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum BranchTarget {
    /// The session's active leaf.
    ActiveLeaf,
    /// No message: the turn starts a new root.
    Root,
    /// The message with this id.
    Message(String),
}

/// The accepted message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SendInputReply {
    /// User message id; the message of a started turn is already stored.
    pub message_id: String,
    /// What happened to the message.
    pub disposition: InputDisposition,
}

/// What happened to an accepted message.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum InputDisposition {
    /// It started a turn.
    Started,
    /// It waits to interrupt the running turn.
    QueuedSteer,
    /// It waits for the running turn to end.
    QueuedFollowUp,
}

/// A session whose turn to cancel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct AbortSessionRequest {
    /// Session to stop.
    pub session_id: String,
}
