use serde::{Deserialize, Serialize};

use super::enums::{
    AnthropicCacheControl, AnthropicEffort, AnthropicServiceTier, AnthropicSpeed,
    AnthropicThinkingDisplay, AnthropicThinkingType, AnthropicToolChoice,
    AnthropicWebSearchOptions,
};

/// Active per-turn options for `ApiFormat::Anthropic`; `None` omits the wire key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AnthropicOptions {
    /// Active `stream` boolean (`Some(true)` uses SSE; `Some(false)` or `None` parses single JSON).
    pub stream: Option<bool>,
    /// Active `max_tokens` ceiling.
    pub max_tokens: Option<u32>,
    /// Active `output_config.effort` value.
    pub effort: Option<AnthropicEffort>,
    /// Active `thinking.type` mode.
    pub thinking: Option<AnthropicThinkingType>,
    /// Active `thinking.display` mode.
    pub thinking_display: Option<AnthropicThinkingDisplay>,
    /// Active legacy `thinking.budget_tokens` value (used when `thinking == Enabled`).
    pub thinking_budget_tokens: Option<u32>,
    /// Active official `web_search_20250305` server tool options.
    pub web_search: Option<AnthropicWebSearchOptions>,
    /// Active DeepSeek `deepseek_web_search` server tool toggle.
    pub deepseek_web_search: bool,
    /// Active top-level `cache_control` configuration.
    pub cache_control: Option<AnthropicCacheControl>,
    /// Active `tool_choice` mode.
    pub tool_choice: Option<AnthropicToolChoice>,
    /// Active `tool_choice.disable_parallel_tool_use` boolean.
    pub disable_parallel_tool_use: Option<bool>,
    /// Active `service_tier` value.
    pub service_tier: Option<AnthropicServiceTier>,
    /// Active `speed` value.
    pub speed: Option<AnthropicSpeed>,
    /// Active `stop_sequences` list; empty omits `"stop_sequences"`.
    pub stop_sequences: Vec<String>,
    /// Active legacy / third-party `temperature` sampling parameter.
    pub temperature: Option<f64>,
    /// Active legacy / third-party `top_p` nucleus sampling parameter.
    pub top_p: Option<f64>,
    /// Active legacy / third-party `top_k` sampling parameter.
    pub top_k: Option<u32>,
}

/// Resolved wire configuration attached to [`crate::ModelRequest`] for `Anthropic`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AnthropicRequest {
    /// Validated per-turn options intersected with the model's Layer-1 capabilities.
    pub options: AnthropicOptions,
}
