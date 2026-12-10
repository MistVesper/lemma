use serde::{Deserialize, Serialize};

/// Format-scoped state required to replay a [`ThinkingContent`](crate::ThinkingContent)
/// block verbatim to its originating API format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "format", rename_all = "snake_case")]
pub enum ThinkingReplay {
    /// Anthropic signed thinking block (`/v1/messages`).
    Anthropic {
        /// Opaque cryptographic signature verifying the thinking text.
        signature: String,
    },
    /// Anthropic redacted thinking block (`/v1/messages`).
    AnthropicRedacted {
        /// Opaque encrypted payload replayed as `redacted_thinking`.
        data: String,
    },
    /// OpenAI Responses reasoning item (`/v1/responses`).
    OpenAiResponses {
        /// Reasoning output item identifier (`rs_...`).
        id: String,
        /// Stateless encrypted reasoning state (`reasoning.encrypted_content`).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        encrypted_content: Option<String>,
    },
    /// Gemini thought part (`:streamGenerateContent`).
    Gemini {
        /// Opaque `thoughtSignature` echoed on the `thought` part.
        thought_signature: String,
    },
}
