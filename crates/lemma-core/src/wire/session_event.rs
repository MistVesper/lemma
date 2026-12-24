use serde::{Deserialize, Serialize};

use crate::failure::Failure;
use crate::wire::content_block::WebSearchBlock;
use crate::wire::message::Message;

/// One numbered event of a session run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct SessionEvent {
    /// Position in the session's current epoch, counted from 1.
    pub seq: i64,
    /// When the event occurred.
    pub occurred_at: i64,
    /// What occurred.
    pub kind: SessionEventKind,
}

/// What a [`SessionEvent`] reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum SessionEventKind {
    /// A stored user message started a turn.
    TurnStarted(TurnStart),
    /// An assistant message started streaming.
    StepStarted(StepStart),
    /// More text of a text block.
    TextDelta(BlockDelta),
    /// More text of a thinking block.
    ThinkingDelta(BlockDelta),
    /// A tool started running.
    ToolCallStarted(ToolCallStart),
    /// A running tool printed output.
    ToolCallUpdated(ToolCallOutput),
    /// The provider started a web search.
    WebSearchStarted(WebSearchStart),
    /// The provider finished a web search.
    WebSearchFinished(WebSearchBlock),
    /// A message settled in the tree.
    MessageSettled(Box<Message>),
    /// The queue changed to these inputs, steering ones first.
    QueueUpdated(Vec<QueuedInput>),
    /// The turn completed.
    TurnDone,
    /// The run was cancelled.
    TurnAborted,
    /// The run failed.
    TurnError(Failure),
}

/// The user message that started a turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct TurnStart {
    /// User message id.
    pub message_id: String,
    /// Parent message; absent for a root message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    /// Message text.
    pub content: String,
    /// Provider that answers.
    pub provider_id: String,
    /// Model id on that provider.
    pub model: String,
}

/// The assistant message a step streams into.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct StepStart {
    /// Assistant message id.
    pub message_id: String,
    /// Parent message.
    pub parent_id: String,
    /// Provider that answers.
    pub provider_id: String,
    /// Model id on that provider.
    pub model: String,
}

/// Text appended to one block of the streaming message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct BlockDelta {
    /// Position of the block in the message, counted from 0.
    pub block_index: i32,
    /// Appended text.
    pub content: String,
}

/// A tool that started running.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ToolCallStart {
    /// Position of the block in the message, counted from 0.
    pub block_index: i32,
    /// Id of the tool call.
    pub call_id: String,
    /// Name of the tool.
    pub name: String,
    /// JSON text of the arguments object.
    pub arguments: String,
}

/// Output a running tool printed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ToolCallOutput {
    /// Id of the tool call.
    pub call_id: String,
    /// Appended output. Once every watcher has read the middle of a long output, one
    /// `[N bytes omitted]` update replaces it.
    pub output_delta: String,
}

/// A web search the provider started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct WebSearchStart {
    /// Position of the block in the message, counted from 0.
    pub block_index: i32,
    /// Id of the search.
    pub id: String,
    /// Query or fetched URL; empty when not known yet.
    pub query: String,
}

/// One message waiting for the running turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct QueuedInput {
    /// User message id.
    pub message_id: String,
    /// Message text.
    pub content: String,
    /// Provider that will answer.
    pub provider_id: String,
    /// Model id on that provider.
    pub model: String,
    /// Queue the message waits in.
    pub delivery: QueueDelivery,
}

/// Queue of a [`QueuedInput`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum QueueDelivery {
    /// Interrupts the running turn after its current tool call or step.
    Steer,
    /// Runs after the running turn.
    FollowUp,
}
