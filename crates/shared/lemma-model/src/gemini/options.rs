use serde::{Deserialize, Serialize};

use super::enums::{
    GeminiFunctionCallingMode, GeminiMediaResolution, GeminiServiceTier, GeminiThinkingLevel,
};

/// Active per-turn options for `ApiFormat::Gemini`; `None` omits the wire key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GeminiOptions {
    /// Active endpoint streaming mode (`Some(true)` uses `:streamGenerateContent?alt=sse`).
    pub stream: Option<bool>,
    /// Active top-level `store` request logging toggle.
    pub store: Option<bool>,
    /// Active `generationConfig.thinkingConfig.thinkingLevel` value.
    pub thinking_level: Option<GeminiThinkingLevel>,
    /// Active legacy `generationConfig.thinkingConfig.thinkingBudget` value.
    pub thinking_budget: Option<i32>,
    /// Active `generationConfig.thinkingConfig.includeThoughts` boolean.
    pub include_thoughts: Option<bool>,
    /// Active top-level `serviceTier` value.
    pub service_tier: Option<GeminiServiceTier>,
    /// Active `generationConfig.maxOutputTokens` ceiling.
    pub max_output_tokens: Option<u32>,
    /// Active `toolConfig.functionCallingConfig.mode` value.
    pub function_calling_mode: Option<GeminiFunctionCallingMode>,
    /// Active `tools[]: { "googleSearch": {} }` toggle.
    pub google_search: bool,
    /// Active `tools[]: { "urlContext": {} }` toggle.
    pub url_context: bool,
    /// Active `generationConfig.temperature` sampling parameter.
    pub temperature: Option<f64>,
    /// Active `generationConfig.topP` nucleus sampling parameter.
    pub top_p: Option<f64>,
    /// Active `generationConfig.topK` sampling parameter.
    pub top_k: Option<u32>,
    /// Active `generationConfig.stopSequences` list; empty omits `"stopSequences"`.
    pub stop_sequences: Vec<String>,
    /// Active `generationConfig.presencePenalty` parameter.
    pub presence_penalty: Option<f64>,
    /// Active `generationConfig.frequencyPenalty` parameter.
    pub frequency_penalty: Option<f64>,
    /// Active `generationConfig.seed` decoding seed.
    pub seed: Option<i32>,
    /// Active `generationConfig.mediaResolution` value.
    pub media_resolution: Option<GeminiMediaResolution>,
}

/// Resolved wire configuration attached to [`crate::ModelRequest`] for `Gemini`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GeminiRequest {
    /// Validated per-turn options intersected with the model's Layer-1 capabilities.
    pub options: GeminiOptions,
}
