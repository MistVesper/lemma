use serde::{Deserialize, Serialize};

use super::enums::{
    GeminiFunctionCallingMode, GeminiMediaResolution, GeminiServiceTier, GeminiThinkingLevel,
};

/// Layer-1 boolean feature with an optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiBoolFeature {
    /// Initial session default (`None` leaves the switch off by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<bool>,
}

/// Layer-1 `maxOutputTokens` ceiling with an optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiTokenLimitFeature {
    /// Upper bound accepted by this model.
    pub max: u32,
    /// Initial session default (`None` leaves the switch off by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<u32>,
}

/// Layer-1 unsigned integer range feature (`[min, max]`) with an optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiIntRangeFeature {
    /// Inclusive lower bound.
    pub min: u32,
    /// Inclusive upper bound.
    pub max: u32,
    /// Initial session default (`None` leaves the switch off by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<u32>,
}

/// Layer-1 signed `thinkingBudget` range (`[min, max]`, allowing `-1` dynamic and `0` disabled).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiThinkingBudgetFeature {
    /// Inclusive lower bound (typically `-1` or `0`).
    pub min: i32,
    /// Inclusive upper bound.
    pub max: i32,
    /// Initial session default (`None` leaves the switch off by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<i32>,
}

/// Layer-1 float range feature (`[min, max]`) with an optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct GeminiFloatRangeFeature {
    /// Inclusive lower bound.
    pub min: f64,
    /// Inclusive upper bound.
    pub max: f64,
    /// Initial session default (`None` leaves the switch off by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<f64>,
}

/// Layer-1 `seed` feature with an optional initial session default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiSeedFeature {
    /// Initial session default (`None` leaves the switch off by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<i32>,
}

/// Layer-1 `stopSequences` list capacity.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiStopSequencesFeature {
    /// Maximum number of stop sequences accepted by the model.
    pub max_sequences: u32,
}

/// Layer-1 `thinkingConfig.thinkingLevel` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiThinkingLevelFeature {
    /// Allowed `thinkingLevel` values on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<GeminiThinkingLevel>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<GeminiThinkingLevel>,
}

/// Layer-1 `serviceTier` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiServiceTierFeature {
    /// Allowed `serviceTier` values on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<GeminiServiceTier>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<GeminiServiceTier>,
}

/// Layer-1 `functionCallingConfig.mode` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiFunctionCallingModeFeature {
    /// Allowed `functionCallingConfig.mode` values on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<GeminiFunctionCallingMode>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<GeminiFunctionCallingMode>,
}

/// Layer-1 `generationConfig.mediaResolution` subset and optional initial session default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GeminiMediaResolutionFeature {
    /// Allowed `mediaResolution` values on this model.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<GeminiMediaResolution>,
    /// Initial session default when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<GeminiMediaResolution>,
}

/// Layer-1 capability configuration of a `Gemini` `generateContent` model.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GeminiFeatures {
    /// Supports `functionDeclarations` and tool-call history.
    #[serde(default)]
    pub tools: bool,
    /// Accepts image media parts.
    #[serde(default)]
    pub image_input: bool,
    /// Accepts audio media parts.
    #[serde(default)]
    pub audio_input: bool,
    /// Accepts PDF and document media parts.
    #[serde(default)]
    pub file_input: bool,
    /// Accepts video media parts.
    #[serde(default)]
    pub video_input: bool,
    /// Supports `tools[]: { "googleSearch": {} }` grounding.
    #[serde(default)]
    pub google_search: bool,
    /// Supports `tools[]: { "urlContext": {} }` server-side URL retrieval.
    #[serde(default)]
    pub url_context: bool,
    /// Endpoint streaming action (`:streamGenerateContent?alt=sse` vs `:generateContent`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stream: Option<GeminiBoolFeature>,
    /// Top-level `store` request logging toggle.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<GeminiBoolFeature>,
    /// `generationConfig.thinkingConfig.thinkingLevel` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_level: Option<GeminiThinkingLevelFeature>,
    /// Legacy `generationConfig.thinkingConfig.thinkingBudget` capability (Gemini 2.5).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_budget: Option<GeminiThinkingBudgetFeature>,
    /// `generationConfig.thinkingConfig.includeThoughts` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include_thoughts: Option<GeminiBoolFeature>,
    /// Top-level `serviceTier` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service_tier: Option<GeminiServiceTierFeature>,
    /// `generationConfig.maxOutputTokens` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_output_tokens: Option<GeminiTokenLimitFeature>,
    /// `toolConfig.functionCallingConfig.mode` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function_calling_mode: Option<GeminiFunctionCallingModeFeature>,
    /// `generationConfig.temperature` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<GeminiFloatRangeFeature>,
    /// `generationConfig.topP` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<GeminiFloatRangeFeature>,
    /// `generationConfig.topK` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_k: Option<GeminiIntRangeFeature>,
    /// `generationConfig.stopSequences` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stop_sequences: Option<GeminiStopSequencesFeature>,
    /// `generationConfig.presencePenalty` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence_penalty: Option<GeminiFloatRangeFeature>,
    /// `generationConfig.frequencyPenalty` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency_penalty: Option<GeminiFloatRangeFeature>,
    /// `generationConfig.seed` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<GeminiSeedFeature>,
    /// `generationConfig.mediaResolution` capability.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub media_resolution: Option<GeminiMediaResolutionFeature>,
}
