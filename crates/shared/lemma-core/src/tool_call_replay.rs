use serde::{Deserialize, Serialize};

/// Format-scoped state required to replay a [`ToolCall`](crate::ToolCall)
/// block verbatim to its originating API format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "format", rename_all = "snake_case")]
pub enum ToolCallReplay {
    /// OpenAI Responses `function_call` output item identifier (`fc_...`).
    OpenAiResponses {
        /// Upstream output item `id` paired with `call_id`.
        item_id: String,
    },
    /// Gemini `functionCall` part signature.
    Gemini {
        /// Opaque `thoughtSignature` echoed on the `functionCall` part.
        thought_signature: String,
    },
}
