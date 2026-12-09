use serde::{Deserialize, Serialize};

use crate::openai_chat::OpenaiPromptCacheMode;

/// Wire values of `reasoning.summary` on OpenAI Responses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenaiReasoningSummary {
    /// Selects the most detailed summarizer available for the model (`"auto"`).
    Auto,
    /// Brief reasoning summary (`"concise"`).
    Concise,
    /// Comprehensive reasoning summary (`"detailed"`).
    Detailed,
}

impl OpenaiReasoningSummary {
    /// Wire string written to `"reasoning.summary"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Concise => "concise",
            Self::Detailed => "detailed",
        }
    }
}

/// Wire values of `reasoning.context` on OpenAI Responses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenaiReasoningContext {
    /// Uses the model family's default context mode (`"auto"`).
    Auto,
    /// Limits reasoning replay to the active turn (`"current_turn"`).
    CurrentTurn,
    /// Replays reasoning items across all turns (`"all_turns"`).
    AllTurns,
}

impl OpenaiReasoningContext {
    /// Wire string written to `"reasoning.context"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::CurrentTurn => "current_turn",
            Self::AllTurns => "all_turns",
        }
    }
}

/// Wire values of `reasoning.mode` on OpenAI Responses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenaiReasoningMode {
    /// Standard execution mode (`"standard"`).
    Standard,
    /// Heavy multi-path pro reasoning mode (`"pro"`).
    Pro,
}

impl OpenaiReasoningMode {
    /// Wire string written to `"reasoning.mode"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Pro => "pro",
        }
    }
}

/// Wire values of `service_tier` on OpenAI Responses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenaiResponsesServiceTier {
    /// Project default service tier (`"auto"`).
    Auto,
    /// Standard pricing and performance (`"default"`).
    Default,
    /// Flex processing tier (`"flex"`).
    Flex,
    /// Scale tier (`"scale"`).
    Scale,
    /// Priority processing tier (`"priority"`).
    Priority,
    /// Fast processing tier (`"fast"`).
    Fast,
    /// Ultrafast processing tier (`"ultrafast"`).
    Ultrafast,
}

impl OpenaiResponsesServiceTier {
    /// Wire string written to `"service_tier"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Default => "default",
            Self::Flex => "flex",
            Self::Scale => "scale",
            Self::Priority => "priority",
            Self::Fast => "fast",
            Self::Ultrafast => "ultrafast",
        }
    }
}

/// Wire values of `prompt_cache_options.ttl` on OpenAI Responses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpenaiResponsesPromptCacheTtl {
    /// 30-minute minimum cache lifetime (`"30m"`).
    #[serde(rename = "30m")]
    M30,
    /// 12-hour minimum cache lifetime (`"12h"`).
    #[serde(rename = "12h")]
    H12,
}

impl OpenaiResponsesPromptCacheTtl {
    /// Wire string written to `"ttl"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::M30 => "30m",
            Self::H12 => "12h",
        }
    }
}

/// Per-turn `prompt_cache_options` object for OpenAI Responses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiResponsesPromptCacheOptions {
    /// Implicit or explicit-only breakpoint placement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<OpenaiPromptCacheMode>,
    /// Minimum cache lifetime (`"30m"` or `"12h"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<OpenaiResponsesPromptCacheTtl>,
}
