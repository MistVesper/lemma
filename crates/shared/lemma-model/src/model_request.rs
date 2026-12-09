use lemma_core::{Message, ToolSpec};

use crate::openai_chat::OpenaiChatRequest;

/// One streaming model call: what a step sends to its adapter.
#[derive(Debug, Clone, Default)]
pub struct ModelRequest {
    /// Model id as the vendor expects it.
    pub model: String,
    /// Active session id, used when the model enables session-scoped prompt cache keys.
    pub session_id: Option<String>,
    /// Instructions sent ahead of the history; `None` sends none.
    pub system_prompt: Option<String>,
    /// Session history in canonical form.
    pub messages: Vec<Message>,
    /// Tool definitions advertised to the model; empty disables tool use.
    pub tools: Vec<ToolSpec>,
    /// Format-specific parameters for `ApiFormat::OpenAiCompatible` calls.
    pub openai_chat: OpenaiChatRequest,
}
