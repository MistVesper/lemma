use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::usage::Usage;
use crate::wire::content_block::ContentBlock;

/// One settled message in a session's tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct Message {
    /// Message id.
    pub id: String,
    /// Parent message; absent for a root message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    /// Author of the message.
    pub role: MessageRole,
    /// Visible content in order.
    pub blocks: Vec<ContentBlock>,
    /// Provider that generated an assistant message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<String>,
    /// Model id that generated an assistant message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Tokens an assistant message consumed and produced, when the provider reported them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// How the message settled.
    pub status: MessageStatus,
    /// When the message was created.
    pub created_at: i64,
    /// Why the reply failed; present only with [`MessageStatus::Error`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failure: Option<Failure>,
    /// The tool execution a [`MessageRole::Tool`] message reports.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_result: Option<ToolResult>,
    /// Branch label the user assigned.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// Whether the provider's content policy ended the reply early.
    pub content_filtered: bool,
}

/// Author of a [`Message`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum MessageRole {
    /// The user.
    User,
    /// The model.
    Assistant,
    /// A tool the model called.
    Tool,
}

/// How a [`Message`] settled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum MessageStatus {
    /// The message is complete.
    Done,
    /// The reply was cancelled.
    Aborted,
    /// The reply failed.
    Error,
}

/// The tool execution behind a tool message, whose blocks hold the output the model reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ToolResult {
    /// Id of the tool call.
    pub tool_call_id: String,
    /// Name of the tool.
    pub tool_name: String,
    /// Whether the tool reported a failure.
    pub is_error: bool,
    /// JSON text of the metadata only clients read, when the tool returned any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<String>,
    /// When the execution started.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub started_at: Option<i64>,
    /// When the result arrived.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<i64>,
}
