use serde::{Deserialize, Serialize};

use crate::openai_chat::{
    OpenaiPromptCacheRetention, OpenaiReasoningEffort, OpenaiToolChoice, OpenaiVerbosity,
    OpenaiWebSearchOptions,
};

use super::enums::{
    OpenaiReasoningContext, OpenaiReasoningMode, OpenaiReasoningSummary,
    OpenaiResponsesPromptCacheOptions, OpenaiResponsesServiceTier,
};

/// Active per-turn options for `ApiFormat::OpenAiResponses`; `None` omits the wire key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OpenaiResponsesOptions {
    /// Active `stream` boolean (`Some(true)` uses SSE; `Some(false)` or `None` parses single JSON).
    pub stream: Option<bool>,
    /// Active `store` boolean.
    pub store: Option<bool>,
    /// Active `reasoning.effort` value.
    pub reasoning_effort: Option<OpenaiReasoningEffort>,
    /// Active `reasoning.summary` value.
    pub reasoning_summary: Option<OpenaiReasoningSummary>,
    /// Active `reasoning.context` value.
    pub reasoning_context: Option<OpenaiReasoningContext>,
    /// Active `reasoning.mode` value.
    pub reasoning_mode: Option<OpenaiReasoningMode>,
    /// Active `service_tier` value.
    pub service_tier: Option<OpenaiResponsesServiceTier>,
    /// Active built-in `web_search` tool options.
    pub web_search: Option<OpenaiWebSearchOptions>,
    /// Active `tool_choice` mode.
    pub tool_choice: Option<OpenaiToolChoice>,
    /// Active `max_output_tokens` ceiling.
    pub max_output_tokens: Option<u32>,
    /// Active `max_tool_calls` ceiling.
    pub max_tool_calls: Option<u32>,
    /// Active `text.verbosity` value.
    pub text_verbosity: Option<OpenaiVerbosity>,
    /// Active `prompt_cache_options` object.
    pub prompt_cache_options: Option<OpenaiResponsesPromptCacheOptions>,
    /// Active legacy `prompt_cache_retention` value.
    pub prompt_cache_retention: Option<OpenaiPromptCacheRetention>,
    /// Active `temperature` sampling parameter.
    pub temperature: Option<f64>,
    /// Active `top_p` nucleus sampling parameter.
    pub top_p: Option<f64>,
    /// Active `parallel_tool_calls` boolean.
    pub parallel_tool_calls: Option<bool>,
}

/// Resolved wire configuration attached to [`crate::ModelRequest`] for `OpenAiResponses`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenaiResponsesRequest {
    /// Appends `"reasoning.encrypted_content"` to `include` when `true`.
    pub encrypted_reasoning: bool,
    /// Emits `"prompt_cache_key": "<session_id>"` when `true` and `ModelRequest.session_id` is present.
    pub prompt_cache_key: bool,
    /// Validated per-turn options intersected with the model's Layer-1 capabilities.
    pub options: OpenaiResponsesOptions,
}
