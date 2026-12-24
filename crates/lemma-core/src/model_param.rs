use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Static boolean capabilities mounted on a model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ModelCapabilities {
    /// Function tool calling.
    pub tools: bool,
    /// Image attachments in user messages.
    pub image_input: bool,
    /// Audio attachments in user messages.
    pub audio_input: bool,
    /// Video attachments in user messages.
    pub video_input: bool,
    /// Document/file attachments in user messages.
    pub file_input: bool,
    /// Sends system prompt under `"developer"` role (OpenAI Chat).
    pub developer_role: bool,
    /// Requests `stream_options.include_usage` when streaming (OpenAI Chat).
    pub stream_include_usage: bool,
    /// Sends session ID as `prompt_cache_key` (OpenAI Chat / Responses).
    pub prompt_cache_key: bool,
    /// Requests `reasoning.encrypted_content` for multi-turn replay (OpenAI Responses).
    pub encrypted_reasoning: bool,
    /// Mounts DeepSeek server-side web search and URL reading tools.
    pub deepseek_web_search: bool,
    /// Mounts GLM server-side web search tool.
    pub glm_web_search: bool,
    /// Mounts Gemini Google Search grounding tool.
    pub google_search: bool,
    /// Mounts Gemini URL context grounding tool.
    pub url_context: bool,
    /// Replays reasoning on every assistant message, as an empty string or block when the
    /// message has none (OpenAI Chat / Anthropic endpoints of DeepSeek and Kimi).
    pub always_replay_reasoning: bool,
    /// Lets the provider drop thinking blocks whose conversation prefix changed instead of
    /// rejecting the request (Anthropic).
    pub thinking_block_binding: bool,
    /// Accepts instructions as messages between conversation turns.
    pub inline_instructions: bool,
}

/// Algebraic value domain declared for a mounted model parameter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(optional_fields))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ParamDomain {
    /// Boolean flag parameter with an optional session default.
    Bool {
        /// Default value applied when a turn uses model defaults.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default_value: Option<bool>,
    },
    /// Integer interval parameter with optional bounds and default.
    IntRange {
        /// Inclusive lower bound, when bounded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min: Option<i64>,
        /// Inclusive upper bound, when bounded.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max: Option<i64>,
        /// Default value applied when a turn uses model defaults.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default_value: Option<i64>,
    },
    /// Finite floating-point interval parameter.
    FloatRange {
        /// Inclusive finite lower bound.
        min: f64,
        /// Inclusive finite upper bound.
        max: f64,
        /// Default value applied when a turn uses model defaults.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default_value: Option<f64>,
    },
    /// Discrete string choice parameter.
    Enum {
        /// Non-empty list of allowed wire values in catalog order.
        values: Vec<String>,
        /// Default wire value applied when a turn uses model defaults.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        default_value: Option<String>,
    },
    /// Bounded list of non-empty strings (such as stop sequences).
    StringList {
        /// Maximum number of items (`>= 1`).
        max_items: i32,
    },
}

/// One mounted request parameter specification on a model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Record))]
pub struct ParamSpec {
    /// Canonical parameter key from the parameter catalog.
    pub key: String,
    /// Value domain and optional default value.
    pub domain: ParamDomain,
}

/// Runtime value supplied for one parameter on a user turn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ParamValue {
    /// Boolean value.
    Bool(bool),
    /// 64-bit signed integer value.
    Int(i64),
    /// 64-bit floating-point value.
    Float(f64),
    /// Wire enum string value.
    Str(String),
    /// List of strings.
    Strings(Vec<String>),
}

impl ParamValue {
    pub(crate) fn as_bool(&self) -> Option<bool> {
        if let Self::Bool(b) = self {
            Some(*b)
        } else {
            None
        }
    }

    pub(crate) fn as_int(&self) -> Option<i64> {
        if let Self::Int(n) = self {
            Some(*n)
        } else {
            None
        }
    }

    pub(crate) fn as_pos_int(&self) -> Option<i64> {
        self.as_int().filter(|&n| n >= 1)
    }

    pub(crate) fn as_float(&self) -> Option<f64> {
        if let Self::Float(f) = self
            && f.is_finite()
        {
            Some(*f)
        } else {
            None
        }
    }

    pub(crate) fn as_str(&self) -> Option<String> {
        if let Self::Str(s) = self {
            Some(s.clone())
        } else {
            None
        }
    }

    pub(crate) fn as_strings(&self) -> Vec<String> {
        if let Self::Strings(items) = self {
            items.clone()
        } else {
            Vec::new()
        }
    }
}

pub(crate) fn clamp_i64(val: i64, min: Option<i64>, max: Option<i64>) -> Option<i64> {
    let after_min = min.map_or(val, |lo| val.max(lo));
    Some(match (min, max) {
        (Some(lo), Some(hi)) if lo > hi => after_min,
        (_, Some(hi)) => after_min.min(hi),
        (_, None) => after_min,
    })
}

pub(crate) fn clamp_f64(val: f64, min: f64, max: f64) -> Option<f64> {
    val.is_finite().then(|| {
        if min.is_finite() && max.is_finite() && min <= max {
            val.clamp(min, max)
        } else {
            val
        }
    })
}

/// Per-turn parameter selection semantics.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "case", content = "value", rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum TurnParams {
    /// Applies every mounted parameter's `default_value`.
    #[default]
    ModelDefaults,
    /// Sends only the given mounted keys.
    Explicit(HashMap<String, ParamValue>),
}

/// Per-turn web search routing mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum WebSearchMode {
    /// Disables both vendor built-in web search and local web tools.
    Off,
    /// Enables vendor built-in web search when mounted on the model.
    Builtin,
    /// Offers local `web_search` and `web_fetch` tools without vendor built-in search.
    Tool,
}

/// Client UI surface where a capability or parameter appears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[cfg_attr(feature = "uniffi", derive(uniffi::Enum))]
pub enum ParamSurface {
    /// Static model capability switch in the model editor.
    Capability,
    /// Quick selector row inside the composer model popover.
    Pill,
    /// Advanced request parameters drawer/panel.
    Params,
    /// Web search mode configuration surface.
    Web,
}

/// Whether a rejected [`ParamSpec`] breaks a value a user edits or the catalog schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParamViolation {
    /// Bounds, defaults, or limits a user edits on a mounted parameter.
    OutOfRange,
    /// Key, domain variant, or duplicate key no client can produce.
    Unsupported,
}

/// Failure validating a model's declared [`ParamSpec`] list against an [`crate::ApiFormat`].
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("invalid model parameter `{key}`: {reason}")]
pub struct ParamValidationError {
    /// Parameter key that failed validation.
    pub key: String,
    /// Diagnostic reason.
    pub reason: &'static str,
    /// Whether a user can fix the declaration or the catalog schema rejects it.
    pub violation: ParamViolation,
}
