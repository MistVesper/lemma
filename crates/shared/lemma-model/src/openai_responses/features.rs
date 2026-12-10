use serde::{Deserialize, Serialize};

use crate::openai_chat::{
    OpenaiBoolFeature, OpenaiFloatRangeFeature, OpenaiPromptCacheRetentionFeature,
    OpenaiReasoningEffortFeature, OpenaiTokenLimitFeature, OpenaiToolChoiceFeature,
    OpenaiVerbosityFeature, OpenaiWebSearchOptionsFeature,
};

use super::enums::{
    OpenaiReasoningContext, OpenaiReasoningMode, OpenaiReasoningSummary,
    OpenaiResponsesPromptCacheOptions, OpenaiResponsesPromptCacheTtl, OpenaiResponsesServiceTier,
};

/// Layer-1 `reasoning.summary` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiReasoningSummaryFeature {
    /// Allowed summary levels on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<OpenaiReasoningSummary>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<OpenaiReasoningSummary>,
}

/// Layer-1 `reasoning.context` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiReasoningContextFeature {
    /// Allowed context modes on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<OpenaiReasoningContext>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<OpenaiReasoningContext>,
}

/// Layer-1 `reasoning.mode` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiReasoningModeFeature {
    /// Allowed execution modes on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<OpenaiReasoningMode>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<OpenaiReasoningMode>,
}

/// Layer-1 `service_tier` subset and optional initial session default for OpenAI Responses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiResponsesServiceTierFeature {
    /// Allowed service tiers on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<OpenaiResponsesServiceTier>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<OpenaiResponsesServiceTier>,
}

/// Layer-1 `prompt_cache_options` capability for OpenAI Responses.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiResponsesPromptCacheOptionsFeature {
    /// Allowed `ttl` values on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ttls: Vec<OpenaiResponsesPromptCacheTtl>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<OpenaiResponsesPromptCacheOptions>,
}

/// Layer-1 capability configuration of an `OpenAiResponses` model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OpenaiResponsesFeatures {
    /// Supports function tool declarations and tool-call history.
    #[serde(default)]
    pub tools: bool,
    /// Requests `"reasoning.encrypted_content"` in `include` for stateless multi-turn replay.
    #[serde(default)]
    pub encrypted_reasoning: bool,
    /// Populates `"prompt_cache_key"` with the session id.
    #[serde(default)]
    pub prompt_cache_key: bool,
    /// Accepts `input_image` content parts.
    #[serde(default)]
    pub image_input: bool,
    /// Accepts `input_file` content parts.
    #[serde(default)]
    pub file_input: bool,
    /// `stream` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<OpenaiBoolFeature>,
    /// `store` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<OpenaiBoolFeature>,
    /// `reasoning.effort` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<OpenaiReasoningEffortFeature>,
    /// `reasoning.summary` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_summary: Option<OpenaiReasoningSummaryFeature>,
    /// `reasoning.context` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_context: Option<OpenaiReasoningContextFeature>,
    /// `reasoning.mode` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_mode: Option<OpenaiReasoningModeFeature>,
    /// `service_tier` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<OpenaiResponsesServiceTierFeature>,
    /// Built-in `tools[]: { "type": "web_search" }` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_search: Option<OpenaiWebSearchOptionsFeature>,
    /// `tool_choice` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<OpenaiToolChoiceFeature>,
    /// `max_output_tokens` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<OpenaiTokenLimitFeature>,
    /// `max_tool_calls` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tool_calls: Option<OpenaiTokenLimitFeature>,
    /// `text.verbosity` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_verbosity: Option<OpenaiVerbosityFeature>,
    /// `prompt_cache_options` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_cache_options: Option<OpenaiResponsesPromptCacheOptionsFeature>,
    /// Legacy `prompt_cache_retention` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prompt_cache_retention: Option<OpenaiPromptCacheRetentionFeature>,
    /// `temperature` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<OpenaiFloatRangeFeature>,
    /// `top_p` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<OpenaiFloatRangeFeature>,
    /// `parallel_tool_calls` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parallel_tool_calls: Option<OpenaiBoolFeature>,
}
