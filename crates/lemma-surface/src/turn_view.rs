use lemma_core::Usage;
use serde::{Deserialize, Serialize};

use crate::client_failure::ClientFailure;
use crate::step_summary::StepSummary;
use crate::step_view::StepView;

/// One question on the active path with the reply to it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct TurnView {
    /// Identity of the turn in the list, unchanged when the engine assigns `question_id`.
    pub key: String,
    /// User message id; absent until the engine accepts the question.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question_id: Option<String>,
    /// Text of the question.
    pub question: String,
    /// When the question was asked.
    pub asked_at: i64,
    /// Whether the turn runs, or how it ended.
    pub state: TurnState,
    /// Whether the turn is open and its current reply has no content yet.
    pub pending: bool,
    /// The latest reply; absent before the first one starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply: Option<ReplyView>,
    /// Tokens of every settled reply of the turn; absent while none reported them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// Thinking, tool calls, and web searches in the order they happened.
    pub steps: Vec<StepView>,
    /// What the collapsed steps say.
    pub summary: StepSummary,
}

/// Whether a turn runs, or how it ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum TurnState {
    /// The turn runs.
    Open,
    /// The question has no reply on this path.
    Unanswered,
    /// The turn completed.
    Done,
    /// The turn was cancelled.
    Aborted,
    /// The turn failed.
    Failed(ClientFailure),
}

/// The latest reply of a turn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ReplyView {
    /// Assistant message id.
    pub message_id: String,
    /// Markdown text; empty when the reply has none.
    pub text: String,
    /// Provider that answered.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<String>,
    /// Model id on that provider.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Milliseconds from the question to the end of the reply's last thinking, or to its start
    /// when it has none; absent unless positive.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub elapsed_ms: Option<i64>,
    /// Whether the provider's content policy ended the reply early.
    pub content_filtered: bool,
}
