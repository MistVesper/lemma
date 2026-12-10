use serde::{Deserialize, Serialize};

/// Wire values of `generationConfig.thinkingConfig.thinkingLevel` on Gemini `generateContent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeminiThinkingLevel {
    /// Near-off thinking with minimal latency (`"MINIMAL"`).
    Minimal,
    /// Light reasoning depth (`"LOW"`).
    Low,
    /// Balanced reasoning depth (`"MEDIUM"`).
    Medium,
    /// Thorough reasoning depth (`"HIGH"`).
    High,
    /// Maximum reasoning depth (`"XHIGH"`).
    Xhigh,
}

impl GeminiThinkingLevel {
    /// Wire string written to `"generationConfig.thinkingConfig.thinkingLevel"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Minimal => "MINIMAL",
            Self::Low => "LOW",
            Self::Medium => "MEDIUM",
            Self::High => "HIGH",
            Self::Xhigh => "XHIGH",
        }
    }
}

/// Wire values of top-level `serviceTier` on Gemini `generateContent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeminiServiceTier {
    /// Standard synchronous inference tier (`"standard"`).
    Standard,
    /// Discounted latency-tolerant synchronous tier (`"flex"`).
    Flex,
    /// Low-latency non-sheddable priority tier (`"priority"`).
    Priority,
}

impl GeminiServiceTier {
    /// Wire string written to `"serviceTier"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Flex => "flex",
            Self::Priority => "priority",
        }
    }
}

/// Wire modes of `toolConfig.functionCallingConfig.mode` on Gemini `generateContent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeminiFunctionCallingMode {
    /// Model decides between text and function calls (`"AUTO"`).
    Auto,
    /// Model is forbidden from predicting function calls (`"NONE"`).
    None,
    /// Model is forced to predict a function call (`"ANY"`).
    Any,
    /// Schema-validated function or natural-language output (`"VALIDATED"`).
    Validated,
    /// Sends `"ANY"` only on `step == 0` of a turn, omitting it on follow-up steps.
    AnyFirstStep,
}

impl GeminiFunctionCallingMode {
    /// Wire `"mode"` string for `step` (`0`-based within a user turn), or `None` when omitted.
    #[must_use]
    pub const fn wire_mode_for_step(self, step: u32) -> Option<&'static str> {
        match self {
            Self::Auto => Some("AUTO"),
            Self::None => Some("NONE"),
            Self::Any => Some("ANY"),
            Self::Validated => Some("VALIDATED"),
            Self::AnyFirstStep if step == 0 => Some("ANY"),
            Self::AnyFirstStep => None,
        }
    }
}

/// Wire values of `generationConfig.mediaResolution` on Gemini `generateContent`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeminiMediaResolution {
    /// Lower visual token budget (`"MEDIA_RESOLUTION_LOW"`).
    Low,
    /// Balanced visual token budget (`"MEDIA_RESOLUTION_MEDIUM"`).
    Medium,
    /// High-detail visual token budget (`"MEDIA_RESOLUTION_HIGH"`).
    High,
}

impl GeminiMediaResolution {
    /// Wire string written to `"generationConfig.mediaResolution"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "MEDIA_RESOLUTION_LOW",
            Self::Medium => "MEDIA_RESOLUTION_MEDIUM",
            Self::High => "MEDIA_RESOLUTION_HIGH",
        }
    }
}
