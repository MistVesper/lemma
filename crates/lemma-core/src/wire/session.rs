use serde::{Deserialize, Serialize};

use crate::wire::message::Message;

/// A session without its messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct Session {
    /// Session id.
    pub id: String,
    /// Display title; empty until named.
    pub title: String,
    /// Active leaf message; absent when the session has no active path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf_id: Option<String>,
    /// When the session last changed.
    pub updated_at: i64,
    /// Absolute directory the session's tools run in; absent for a generated workspace.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub directory: Option<String>,
    /// User message of the running turn; absent when the session is idle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_message_id: Option<String>,
}

/// The message tree of a session.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ListMessagesReply {
    /// Every message of the tree, oldest first.
    pub messages: Vec<Message>,
    /// Active leaf message; absent when the session has no active path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub leaf_id: Option<String>,
    /// User message of the running turn; absent when the session is idle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_message_id: Option<String>,
}
