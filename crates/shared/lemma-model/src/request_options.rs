use crate::anthropic::AnthropicOptions;
use crate::gemini::GeminiOptions;
use crate::openai_chat::OpenaiChatOptions;
use crate::openai_responses::OpenaiResponsesOptions;

/// Per-turn web search selection chosen by the caller.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WebSearchMode {
    /// Uses configured local `web_search` tools when available without enabling built-in search.
    #[default]
    Unspecified,
    /// Disables both model built-in web search and local `web_search` tools.
    Off,
    /// Enables the model's mounted built-in web search and omits duplicate local `web_search` tools.
    Builtin,
    /// Uses Lemma's local `web_search` tools and omits model built-in web search.
    Tool,
}

/// Format-scoped per-turn request options submitted alongside a user message.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum RequestOptions {
    /// No format-specific overrides attached.
    #[default]
    None,
    /// Per-turn parameters for `ApiFormat::OpenAiCompatible`.
    OpenaiChat(Box<OpenaiChatOptions>),
    /// Per-turn parameters for `ApiFormat::OpenAiResponses`.
    OpenaiResponses(Box<OpenaiResponsesOptions>),
    /// Per-turn parameters for `ApiFormat::Anthropic`.
    Anthropic(Box<AnthropicOptions>),
    /// Per-turn parameters for `ApiFormat::Gemini`.
    Gemini(Box<GeminiOptions>),
}
