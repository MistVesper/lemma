use serde::{Deserialize, Serialize};

use super::enums::{
    OpenaiPromptCacheOptions, OpenaiPromptCacheRetention, OpenaiPromptCacheTtl,
    OpenaiReasoningEffort, OpenaiSearchContextSize, OpenaiServiceTier, OpenaiThinkingType,
    OpenaiToolChoice, OpenaiVerbosity,
};

/// Layer-1 boolean capability with an optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiBoolFeature {
    /// Initial session value when set; `None` starts turned off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<bool>,
}

/// Layer-1 output-token ceiling and optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiTokenLimitFeature {
    /// Maximum selectable token count.
    pub max: u32,
    /// Initial session value when set; `None` starts turned off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<u32>,
}

/// Layer-1 integer range capability (`min..=max`) and optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiIntRangeFeature {
    /// Minimum allowed value.
    pub min: u32,
    /// Maximum allowed value.
    pub max: u32,
    /// Initial session value when set; `None` starts turned off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<u32>,
}

/// Layer-1 floating-point range capability (`min..=max`) and optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct OpenaiFloatRangeFeature {
    /// Minimum allowed value.
    pub min: f64,
    /// Maximum allowed value.
    pub max: f64,
    /// Initial session value when set; `None` starts turned off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<f64>,
}

/// Layer-1 `stop` sequence capability.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiStopFeature {
    /// Maximum number of stop sequences accepted (`0` defaults to `4`).
    pub max_sequences: u32,
}

/// Layer-1 `reasoning_effort` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiReasoningEffortFeature {
    /// Allowed effort levels on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<OpenaiReasoningEffort>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<OpenaiReasoningEffort>,
}

/// Layer-1 `thinking.type` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiThinkingFeature {
    /// Allowed `thinking.type` values on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<OpenaiThinkingType>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_type: Option<OpenaiThinkingType>,
}

/// Layer-1 `service_tier` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiServiceTierFeature {
    /// Allowed service tiers on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<OpenaiServiceTier>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<OpenaiServiceTier>,
}

/// Layer-1 `web_search_options` capability and allowed `search_context_size` values.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiWebSearchOptionsFeature {
    /// Allowed `search_context_size` values; empty sends `"web_search_options": {}`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub context_sizes: Vec<OpenaiSearchContextSize>,
    /// Default `search_context_size` when built-in search is activated without an explicit size.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_context_size: Option<OpenaiSearchContextSize>,
}

/// Layer-1 `verbosity` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiVerbosityFeature {
    /// Allowed verbosity levels on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<OpenaiVerbosity>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<OpenaiVerbosity>,
}

/// Layer-1 `prompt_cache_options` capability.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiPromptCacheOptionsFeature {
    /// Allowed `ttl` values on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ttls: Vec<OpenaiPromptCacheTtl>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<OpenaiPromptCacheOptions>,
}

/// Layer-1 legacy `prompt_cache_retention` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiPromptCacheRetentionFeature {
    /// Allowed retention policies on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<OpenaiPromptCacheRetention>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<OpenaiPromptCacheRetention>,
}

/// Layer-1 `tool_choice` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiToolChoiceFeature {
    /// Allowed `tool_choice` modes on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<OpenaiToolChoice>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<OpenaiToolChoice>,
}

/// Layer-1 capability configuration of an `OpenAiCompatible` model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OpenaiChatFeatures {
    /// Supports function tool declarations and tool-call history.
    #[serde(default)]
    pub tools: bool,
    /// Sends system instructions as `"role": "developer"` instead of `"system"`.
    #[serde(default)]
    pub developer_role: bool,
    /// Sends `"stream_options": { "include_usage": true }`.
    #[serde(default)]
    pub stream_include_usage: bool,
    /// Populates `"prompt_cache_key"` with the session id.
    #[serde(default)]
    pub prompt_cache_key: bool,
    /// Accepts image content parts.
    #[serde(default)]
    pub image_input: bool,
    /// Accepts audio content parts.
    #[serde(default)]
    pub audio_input: bool,
    /// Accepts PDF/file content parts.
    #[serde(default)]
    pub file_input: bool,
    /// Accepts video content parts.
    #[serde(default)]
    pub video_input: bool,
    /// `reasoning_effort` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<OpenaiReasoningEffortFeature>,
    /// `thinking` (`{ "type": ... }`) capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<OpenaiThinkingFeature>,
    /// `enable_thinking` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enable_thinking: Option<OpenaiBoolFeature>,
    /// `service_tier` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<OpenaiServiceTierFeature>,
    /// OpenAI `web_search_options` built-in search capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_search_options: Option<OpenaiWebSearchOptionsFeature>,
    /// DeepSeek `deepseek_web_search` built-in search capability.
    #[serde(default)]
    pub deepseek_web_search: bool,
    /// GLM `web_search` built-in search capability.
    #[serde(default)]
    pub glm_web_search: bool,
    /// `max_completion_tokens` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_completion_tokens: Option<OpenaiTokenLimitFeature>,
    /// Legacy `max_tokens` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<OpenaiTokenLimitFeature>,
    /// `verbosity` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verbosity: Option<OpenaiVerbosityFeature>,
    /// `prompt_cache_options` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_cache_options: Option<OpenaiPromptCacheOptionsFeature>,
    /// Legacy `prompt_cache_retention` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_cache_retention: Option<OpenaiPromptCacheRetentionFeature>,
    /// `temperature` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<OpenaiFloatRangeFeature>,
    /// `top_p` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<OpenaiFloatRangeFeature>,
    /// `top_k` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_k: Option<OpenaiIntRangeFeature>,
    /// `frequency_penalty` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency_penalty: Option<OpenaiFloatRangeFeature>,
    /// `presence_penalty` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence_penalty: Option<OpenaiFloatRangeFeature>,
    /// `parallel_tool_calls` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallel_tool_calls: Option<OpenaiBoolFeature>,
    /// `stop` sequences capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop: Option<OpenaiStopFeature>,
    /// `stream` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<OpenaiBoolFeature>,
    /// `store` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<OpenaiBoolFeature>,
    /// `tool_choice` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<OpenaiToolChoiceFeature>,
}
