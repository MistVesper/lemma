use serde::{Deserialize, Serialize};

use super::enums::{
    OpenaiPromptCacheOptions, OpenaiPromptCacheRetention, OpenaiReasoningEffort, OpenaiServiceTier,
    OpenaiThinkingType, OpenaiToolChoice, OpenaiVerbosity, OpenaiWebSearchOptions,
};

/// Active per-turn options for `ApiFormat::OpenAiCompatible`; `None` omits the wire key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OpenaiChatOptions {
    /// Active `reasoning_effort` value.
    pub reasoning_effort: Option<OpenaiReasoningEffort>,
    /// Active `thinking.type` value.
    pub thinking: Option<OpenaiThinkingType>,
    /// Active `enable_thinking` boolean.
    pub enable_thinking: Option<bool>,
    /// Active `service_tier` value.
    pub service_tier: Option<OpenaiServiceTier>,
    /// Active `web_search_options` object.
    pub web_search_options: Option<OpenaiWebSearchOptions>,
    /// Appends `deepseek_web_search` and `deepseek_read_url` entries to `tools`.
    pub deepseek_web_search: bool,
    /// Appends GLM's built-in `web_search` entry to `tools`.
    pub glm_web_search: bool,
    /// Active `max_completion_tokens` ceiling.
    pub max_completion_tokens: Option<u32>,
    /// Active legacy `max_tokens` ceiling.
    pub max_tokens: Option<u32>,
    /// Active `verbosity` value.
    pub verbosity: Option<OpenaiVerbosity>,
    /// Active `prompt_cache_options` object.
    pub prompt_cache_options: Option<OpenaiPromptCacheOptions>,
    /// Active legacy `prompt_cache_retention` value.
    pub prompt_cache_retention: Option<OpenaiPromptCacheRetention>,
    /// Active `temperature` sampling parameter.
    pub temperature: Option<f64>,
    /// Active `top_p` nucleus sampling parameter.
    pub top_p: Option<f64>,
    /// Active `top_k` sampling parameter.
    pub top_k: Option<u32>,
    /// Active `frequency_penalty` parameter.
    pub frequency_penalty: Option<f64>,
    /// Active `presence_penalty` parameter.
    pub presence_penalty: Option<f64>,
    /// Active `parallel_tool_calls` boolean.
    pub parallel_tool_calls: Option<bool>,
    /// Active `stop` sequences.
    pub stop: Vec<String>,
    /// Active `stream` boolean (`Some(true)` uses SSE; `Some(false)` or `None` parses single JSON).
    pub stream: Option<bool>,
    /// Active `store` boolean.
    pub store: Option<bool>,
    /// Active `tool_choice` mode.
    pub tool_choice: Option<OpenaiToolChoice>,
}

/// Resolved wire configuration attached to [`crate::ModelRequest`] for `OpenAiCompatible`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct OpenaiChatRequest {
    /// Serializes system instructions with `"role": "developer"` when `true`, `"system"` when `false`.
    pub developer_role: bool,
    /// Emits `"stream_options": { "include_usage": true }` when `true`.
    pub stream_include_usage: bool,
    /// Emits `"prompt_cache_key": "<session_id>"` when `true` and `ModelRequest.session_id` is present.
    pub prompt_cache_key: bool,
    /// Validated per-turn options intersected with the model's Layer-1 capabilities.
    pub options: OpenaiChatOptions,
}
