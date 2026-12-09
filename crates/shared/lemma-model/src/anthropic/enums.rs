use serde::{Deserialize, Serialize};

/// Wire values of `output_config.effort` on Anthropic Messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnthropicEffort {
    /// Fastest, most token-efficient effort (`"low"`).
    Low,
    /// Balanced speed, cost, and reasoning depth (`"medium"`).
    Medium,
    /// Standard thorough reasoning (`"high"`).
    High,
    /// Extended effort for long-horizon agentic work (`"xhigh"`).
    Xhigh,
    /// Unconstrained capability ceiling (`"max"`).
    Max,
}

impl AnthropicEffort {
    /// Wire string written to `"output_config.effort"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Xhigh => "xhigh",
            Self::Max => "max",
        }
    }
}

/// Wire values of `thinking.type` on Anthropic Messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnthropicThinkingType {
    /// Model dynamically decides when and how deeply to think (`"adaptive"`).
    Adaptive,
    /// Legacy manual extended thinking with `budget_tokens` (`"enabled"`).
    Enabled,
    /// Disables thinking blocks (`"disabled"`).
    Disabled,
    /// Skips up-front thinking while keeping progress blocks between tool calls (`"between_tools"`).
    BetweenTools,
}

impl AnthropicThinkingType {
    /// Wire string written to `"thinking.type"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Adaptive => "adaptive",
            Self::Enabled => "enabled",
            Self::Disabled => "disabled",
            Self::BetweenTools => "between_tools",
        }
    }
}

/// Wire values of `thinking.display` on Anthropic Messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnthropicThinkingDisplay {
    /// Streams readable summarized thinking text (`"summarized"`).
    Summarized,
    /// Omits thinking text while still returning the encrypted `signature` (`"omitted"`).
    Omitted,
}

impl AnthropicThinkingDisplay {
    /// Wire string written to `"thinking.display"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Summarized => "summarized",
            Self::Omitted => "omitted",
        }
    }
}

/// Wire values of `cache_control.ttl` on Anthropic Messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnthropicCacheTtl {
    /// 5-minute ephemeral cache lifetime (`"5m"`).
    #[serde(rename = "5m")]
    M5,
    /// 1-hour extended ephemeral cache lifetime (`"1h"`).
    #[serde(rename = "1h")]
    H1,
}

impl AnthropicCacheTtl {
    /// Wire string written to `"cache_control.ttl"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::M5 => "5m",
            Self::H1 => "1h",
        }
    }
}

/// Top-level automatic prompt caching (`cache_control: { "type": "ephemeral", "ttl"?: ... }`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicCacheControl {
    /// Optional explicit TTL (`"5m"` or `"1h"`); `None` uses the server's 5-minute default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ttl: Option<AnthropicCacheTtl>,
}

/// Wire values of `service_tier` on Anthropic Messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnthropicServiceTier {
    /// Uses priority capacity when available (`"auto"`).
    Auto,
    /// Restricts request to standard capacity (`"standard_only"`).
    StandardOnly,
}

impl AnthropicServiceTier {
    /// Wire string written to `"service_tier"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::StandardOnly => "standard_only",
        }
    }
}

/// Wire values of `speed` on Anthropic Messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnthropicSpeed {
    /// Standard output-tokens-per-second inference (`"standard"`).
    Standard,
    /// High output-tokens-per-second Fast Mode (`"fast"`).
    Fast,
}

impl AnthropicSpeed {
    /// Wire string written to `"speed"`.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::Fast => "fast",
        }
    }
}

/// Wire modes of `tool_choice` on Anthropic Messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnthropicToolChoice {
    /// Model decides whether to invoke tools (`{"type": "auto"}`).
    Auto,
    /// Model is forbidden from invoking tools (`{"type": "none"}`).
    None,
    /// Model must invoke at least one tool on every step (`{"type": "any"}`).
    Any,
    /// Sends `{"type": "any"}` only on `step == 0` of a turn, omitting it on follow-up steps.
    AnyFirstStep,
}

impl AnthropicToolChoice {
    /// Wire `"type"` string for `step` (`0`-based within a user turn), or `None` when omitted.
    #[must_use]
    pub const fn wire_type_for_step(self, step: u32) -> Option<&'static str> {
        match self {
            Self::Auto => Some("auto"),
            Self::None => Some("none"),
            Self::Any => Some("any"),
            Self::AnyFirstStep if step == 0 => Some("any"),
            Self::AnyFirstStep => None,
        }
    }
}

/// Per-turn options for Anthropic's `web_search_20250305` server tool.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnthropicWebSearchOptions {
    /// Optional cap on searches within one request (`max_uses >= 1`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_uses: Option<u32>,
}
