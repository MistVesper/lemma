use serde::{Deserialize, Serialize};

use super::enums::{
    AnthropicCacheControl, AnthropicCacheTtl, AnthropicEffort, AnthropicServiceTier,
    AnthropicSpeed, AnthropicThinkingDisplay, AnthropicThinkingType, AnthropicToolChoice,
};

/// Layer-1 boolean feature with an optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicBoolFeature {
    /// Initial session default (`None` leaves the switch off by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<bool>,
}

/// Layer-1 `max_tokens` ceiling with an optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicTokenLimitFeature {
    /// Upper bound accepted by this model.
    pub max: u32,
    /// Initial session default (`None` leaves the switch off by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<u32>,
}

/// Layer-1 integer range feature (`[min, max]`) with an optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicIntRangeFeature {
    /// Inclusive lower bound.
    pub min: u32,
    /// Inclusive upper bound.
    pub max: u32,
    /// Initial session default (`None` leaves the switch off by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<u32>,
}

/// Layer-1 float range feature (`[min, max]`) with an optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct AnthropicFloatRangeFeature {
    /// Inclusive lower bound.
    pub min: f64,
    /// Inclusive upper bound.
    pub max: f64,
    /// Initial session default (`None` leaves the switch off by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<f64>,
}

/// Layer-1 `stop_sequences` list capacity.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicStopSequencesFeature {
    /// Maximum number of stop sequences accepted by the model.
    pub max_sequences: u32,
}

/// Layer-1 `output_config.effort` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicEffortFeature {
    /// Allowed effort levels on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<AnthropicEffort>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<AnthropicEffort>,
}

/// Layer-1 `thinking.type` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicThinkingFeature {
    /// Allowed `thinking.type` values on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub types: Vec<AnthropicThinkingType>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_type: Option<AnthropicThinkingType>,
}

/// Layer-1 `thinking.display` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicThinkingDisplayFeature {
    /// Allowed `thinking.display` values on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<AnthropicThinkingDisplay>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<AnthropicThinkingDisplay>,
}

/// Layer-1 capability for Anthropic's `web_search_20250305` server tool.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicWebSearchFeature {
    /// Optional upper bound for `max_uses` when configured by the caller.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_uses_limit: Option<u32>,
    /// Optional default `max_uses` sent when built-in search is active.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_max_uses: Option<u32>,
}

/// Layer-1 top-level `cache_control` capability.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicCacheControlFeature {
    /// Allowed `ttl` values on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ttls: Vec<AnthropicCacheTtl>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<AnthropicCacheControl>,
}

/// Layer-1 `tool_choice` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicToolChoiceFeature {
    /// Allowed `tool_choice` modes on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<AnthropicToolChoice>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<AnthropicToolChoice>,
}

/// Layer-1 `service_tier` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicServiceTierFeature {
    /// Allowed `service_tier` values on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<AnthropicServiceTier>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<AnthropicServiceTier>,
}

/// Layer-1 `speed` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicSpeedFeature {
    /// Allowed `speed` values on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<AnthropicSpeed>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<AnthropicSpeed>,
}

/// Layer-1 capability configuration of an `Anthropic` Messages model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct AnthropicFeatures {
    /// Supports client tool declarations and tool-call history.
    #[serde(default)]
    pub tools: bool,
    /// Accepts `image` content blocks.
    #[serde(default)]
    pub image_input: bool,
    /// Accepts `document` (PDF/text) content blocks.
    #[serde(default)]
    pub file_input: bool,
    /// Supports DeepSeek `/anthropic` `tools[]: { "type": "deepseek_web_search" }`.
    #[serde(default)]
    pub deepseek_web_search: bool,
    /// `stream` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<AnthropicBoolFeature>,
    /// `max_tokens` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<AnthropicTokenLimitFeature>,
    /// `output_config.effort` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<AnthropicEffortFeature>,
    /// `thinking.type` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking: Option<AnthropicThinkingFeature>,
    /// `thinking.display` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_display: Option<AnthropicThinkingDisplayFeature>,
    /// Legacy `thinking.budget_tokens` capability (only emitted when `thinking == Enabled`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_budget_tokens: Option<AnthropicIntRangeFeature>,
    /// Official `tools[]: { "type": "web_search_20250305", "name": "web_search" }` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_search: Option<AnthropicWebSearchFeature>,
    /// Top-level automatic `cache_control` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_control: Option<AnthropicCacheControlFeature>,
    /// `tool_choice` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<AnthropicToolChoiceFeature>,
    /// `tool_choice.disable_parallel_tool_use` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disable_parallel_tool_use: Option<AnthropicBoolFeature>,
    /// `service_tier` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<AnthropicServiceTierFeature>,
    /// `speed` (Fast Mode) capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<AnthropicSpeedFeature>,
    /// `stop_sequences` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_sequences: Option<AnthropicStopSequencesFeature>,
    /// Legacy / third-party `temperature` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<AnthropicFloatRangeFeature>,
    /// Legacy / third-party `top_p` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<AnthropicFloatRangeFeature>,
    /// Legacy / third-party `top_k` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_k: Option<AnthropicIntRangeFeature>,
}
