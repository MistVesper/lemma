use lemma_core::{Message, ToolSpec};

use crate::anthropic::AnthropicRequest;
use crate::gemini::GeminiRequest;
use crate::openai_chat::OpenaiChatRequest;
use crate::openai_responses::OpenaiResponsesRequest;

/// One streaming or single-JSON model call: what a step sends to its adapter.
#[derive(Debug, Clone, Default)]
pub struct ModelRequest {
    /// Model id as the vendor expects it.
    pub model: String,
    /// Active session id, used when the model enables session-scoped prompt cache keys.
    pub session_id: Option<String>,
    /// Zero-based step index within the active user turn (`0` on the initial request, `1+` after tool results).
    pub step: u32,
    /// Instructions sent ahead of the history; `None` sends none.
    pub system_prompt: Option<String>,
    /// Session history in canonical form.
    pub messages: Vec<Message>,
    /// Tool definitions advertised to the model; empty disables tool use.
    pub tools: Vec<ToolSpec>,
    /// Format-specific parameters for `ApiFormat::OpenAiCompatible` calls.
    pub openai_chat: OpenaiChatRequest,
    /// Format-specific parameters for `ApiFormat::OpenAiResponses` calls.
    pub openai_responses: OpenaiResponsesRequest,
    /// Format-specific parameters for `ApiFormat::Anthropic` calls.
    pub anthropic: AnthropicRequest,
    /// Format-specific parameters for `ApiFormat::Gemini` calls.
    pub gemini: GeminiRequest,
}
