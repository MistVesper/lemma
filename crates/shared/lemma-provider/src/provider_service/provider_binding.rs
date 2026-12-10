use lemma_model::{
    AnthropicRequest, ApiFormat, GeminiRequest, OpenaiChatRequest, OpenaiResponsesRequest,
};

/// A provider adapter bound for one turn, with resolved Layer-1 and turn behavior.
#[derive(Debug)]
pub struct ProviderBinding<A> {
    /// Adapter connected to the selected endpoint.
    pub adapter: A,
    /// API format the turn uses and records on assistant messages.
    pub api_format: ApiFormat,
    /// Whether the selected model supports function tool calling.
    pub tool_calling: bool,
    /// Whether historical thinking blocks may be replayed in context.
    pub thinking_enabled: bool,
    /// Whether Lemma's local `web_search` tool may be offered on this turn.
    pub local_web_search: bool,
    /// Whether Lemma's local `web_fetch` tool may be offered on this turn.
    pub local_web_fetch: bool,
    /// Validated `OpenAiCompatible` request parameters.
    pub openai_chat: OpenaiChatRequest,
    /// Validated `OpenAiResponses` request parameters.
    pub openai_responses: OpenaiResponsesRequest,
    /// Validated `Anthropic` request parameters.
    pub anthropic: AnthropicRequest,
    /// Validated `Gemini` request parameters.
    pub gemini: GeminiRequest,
}
