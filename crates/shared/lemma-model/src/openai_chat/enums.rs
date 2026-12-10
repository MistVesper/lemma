use serde::{Deserialize, Serialize};

/// Wire values of `reasoning_effort` on OpenAI Chat Completions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenaiReasoningEffort {
    /// Disables reasoning tokens (`"none"`).
    None,
    /// Minimal reasoning budget (`"minimal"`).
    Minimal,
    /// Low reasoning budget (`"low"`).
    Low,
    /// Medium reasoning budget (`"medium"`).
    Medium,
    /// High reasoning budget (`"high"`).
    High,
    /// Extra-high reasoning budget (`"xhigh"`).
    Xhigh,
    /// Maximum reasoning budget (`"max"`).
    Max,
}

impl OpenaiReasoningEffort {
    /// Wire string written to `"reasoning_effort"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Minimal => "minimal",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

/// Wire values of `thinking.type` on DeepSeek, GLM, and Kimi Chat Completions endpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenaiThinkingType {
    /// Enables chain-of-thought generation (`"enabled"`).
    Enabled,
    /// Disables chain-of-thought generation (`"disabled"`).
    Disabled,
}

impl OpenaiThinkingType {
    /// Wire string written to `"thinking": { "type": ... }`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Enabled => "enabled",
            Self::Disabled => "disabled",
        }
    }
}

/// Wire values of `service_tier` on OpenAI Chat Completions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenaiServiceTier {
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
}

impl OpenaiServiceTier {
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
        }
    }
}

/// Wire values of `web_search_options.search_context_size` on OpenAI Chat Completions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenaiSearchContextSize {
    /// Compact search context (`"low"`).
    Low,
    /// Balanced search context (`"medium"`).
    Medium,
    /// Expanded search context (`"high"`).
    High,
}

impl OpenaiSearchContextSize {
    /// Wire string written to `"search_context_size"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// Wire values of `verbosity` on OpenAI Chat Completions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenaiVerbosity {
    /// Concise responses (`"low"`).
    Low,
    /// Balanced responses (`"medium"`).
    Medium,
    /// Detailed responses (`"high"`).
    High,
}

impl OpenaiVerbosity {
    /// Wire string written to `"verbosity"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
        }
    }
}

/// Wire values of `prompt_cache_options.mode` on OpenAI Chat Completions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenaiPromptCacheMode {
    /// Automatic implicit prefix breakpoint (`"implicit"`).
    Implicit,
    /// Explicit content-block breakpoints only (`"explicit"`).
    Explicit,
}

impl OpenaiPromptCacheMode {
    /// Wire string written to `"mode"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Implicit => "implicit",
            Self::Explicit => "explicit",
        }
    }
}

/// Wire values of `prompt_cache_options.ttl` on OpenAI Chat Completions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpenaiPromptCacheTtl {
    /// 30-minute minimum cache lifetime (`"30m"`).
    #[serde(rename = "30m")]
    M30,
}

impl OpenaiPromptCacheTtl {
    /// Wire string written to `"ttl"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::M30 => "30m",
        }
    }
}

/// Wire values of legacy `prompt_cache_retention` on OpenAI Chat Completions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpenaiPromptCacheRetention {
    /// Standard in-memory cache retention (`"in_memory"`).
    #[serde(rename = "in_memory")]
    InMemory,
    /// Extended 24-hour cache retention (`"24h"`).
    #[serde(rename = "24h")]
    H24,
}

impl OpenaiPromptCacheRetention {
    /// Wire string written to `"prompt_cache_retention"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InMemory => "in_memory",
            Self::H24 => "24h",
        }
    }
}

/// Per-turn `web_search_options` object for OpenAI Chat Completions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiWebSearchOptions {
    /// Optional search context window guidance (`"low"`, `"medium"`, or `"high"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub search_context_size: Option<OpenaiSearchContextSize>,
}

/// Per-turn `prompt_cache_options` object for OpenAI Chat Completions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenaiPromptCacheOptions {
    /// Implicit or explicit-only breakpoint placement.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<OpenaiPromptCacheMode>,
    /// Minimum cache lifetime applied to breakpoints written by the request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<OpenaiPromptCacheTtl>,
}

/// Wire and turn-step behavior of `tool_choice` on OpenAI endpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenaiToolChoice {
    /// Model decides whether to call tools (`"auto"`).
    Auto,
    /// Prohibits tool calls while keeping `tools` in the prompt cache (`"none"`).
    None,
    /// Forces at least one tool call on every step (`"required"`).
    Required,
    /// Forces at least one tool call on step `0` of a turn and omits `tool_choice` on later steps.
    RequiredFirstStep,
}

impl OpenaiToolChoice {
    /// Wire string written to `"tool_choice"` on `step` (`0`-based within a turn), or `None` when omitted.
    #[must_use]
    pub const fn wire_str(self, step: u32) -> Option<&'static str> {
        match self {
            Self::Auto => Some("auto"),
            Self::None => Some("none"),
            Self::Required => Some("required"),
            Self::RequiredFirstStep => {
                if step == 0 {
                    Some("required")
                } else {
                    Option::None
                }
            }
        }
    }
}
