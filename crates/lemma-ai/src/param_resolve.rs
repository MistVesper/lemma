use std::collections::BTreeMap;

use lemma_core::{
    ApiFormat, ModelCapabilities, ParamDomain, ParamKey, ParamSpec, ParamValue, TurnParams,
    WebSearchMode,
};

use crate::param_derive::derive_turn_plan;
use crate::param_value;

/// OpenAI `prompt_cache_options` composite wire payload.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PromptCacheWire {
    /// Optional cache mode (`"implicit"` or `"explicit"`).
    pub mode: Option<String>,
    /// Optional cache TTL (`"30m"` or `"12h"`).
    pub ttl: Option<String>,
}

/// Anthropic `cache_control` composite wire payload.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CacheControlWire {
    /// Optional ephemeral cache TTL (`"5m"` or `"1h"`).
    pub ttl: Option<String>,
}

/// Active vendor built-in web search configuration for a turn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BuiltinWebSearchWire {
    /// OpenAI Chat `web_search_options` or OpenAI Responses `tools[{type:"web_search"}]`.
    Openai {
        /// Optional `search_context_size` (`"low"`, `"medium"`, `"high"`).
        context_size: Option<String>,
    },
    /// Anthropic `web_search_20250305` server tool.
    Anthropic {
        /// Optional `max_uses` cap (`>= 1`).
        max_uses: Option<i64>,
    },
    /// DeepSeek server-side `deepseek_web_search` and `deepseek_read_url` tools.
    DeepSeek,
    /// GLM server-side `web_search` tool.
    Glm,
    /// Gemini grounding tools.
    Gemini {
        /// Mounts `googleSearch: {}`.
        google_search: bool,
        /// Mounts `urlContext: {}`.
        url_context: bool,
    },
}

/// Concrete wire parameters emitted by an adapter on every step of a turn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ResolvedWireParams {
    /// `stream` flag.
    pub stream: Option<bool>,
    /// `store` flag.
    pub store: Option<bool>,
    /// OpenAI `reasoning_effort` / `reasoning.effort`.
    pub reasoning_effort: Option<String>,
    /// OpenAI Responses `reasoning.summary`.
    pub reasoning_summary: Option<String>,
    /// OpenAI Responses `reasoning.context`.
    pub reasoning_context: Option<String>,
    /// OpenAI Responses `reasoning.mode`.
    pub reasoning_mode: Option<String>,
    /// OpenAI Chat / Anthropic `thinking.type`.
    pub thinking: Option<String>,
    /// Qwen `enable_thinking`.
    pub enable_thinking: Option<bool>,
    /// Anthropic `thinking.display`.
    pub thinking_display: Option<String>,
    /// Anthropic `thinking.budget_tokens`.
    pub thinking_budget_tokens: Option<i64>,
    /// Gemini `thinkingLevel`.
    pub thinking_level: Option<String>,
    /// Gemini `thinkingBudget`.
    pub thinking_budget: Option<i64>,
    /// Gemini `includeThoughts`.
    pub include_thoughts: Option<bool>,
    /// Anthropic `output_config.effort`.
    pub effort: Option<String>,
    /// Vendor `service_tier` / `serviceTier`.
    pub service_tier: Option<String>,
    /// Anthropic `speed`.
    pub speed: Option<String>,
    /// OpenAI Chat `verbosity`.
    pub verbosity: Option<String>,
    /// OpenAI Responses `text.verbosity`.
    pub text_verbosity: Option<String>,
    /// OpenAI Chat `max_completion_tokens`.
    pub max_completion_tokens: Option<i64>,
    /// OpenAI Chat / Anthropic `max_tokens`.
    pub max_tokens: Option<i64>,
    /// OpenAI Responses / Gemini `max_output_tokens`.
    pub max_output_tokens: Option<i64>,
    /// OpenAI Responses `max_tool_calls`.
    pub max_tool_calls: Option<i64>,
    /// OpenAI / Anthropic `tool_choice`; thinking turns Anthropic's `any` into `auto`.
    pub tool_choice: Option<String>,
    /// Gemini `functionCallingConfig.mode`.
    pub function_calling_mode: Option<String>,
    /// OpenAI `parallel_tool_calls`.
    pub parallel_tool_calls: Option<bool>,
    /// Anthropic `tool_choice.disable_parallel_tool_use`.
    pub disable_parallel_tool_use: Option<bool>,
    /// Derived OpenAI `prompt_cache_options`.
    pub prompt_cache: Option<PromptCacheWire>,
    /// OpenAI `prompt_cache_retention`.
    pub prompt_cache_retention: Option<String>,
    /// Derived Anthropic `cache_control`.
    pub cache_control: Option<CacheControlWire>,
    /// Derived vendor built-in web search payload.
    pub builtin_web_search: Option<BuiltinWebSearchWire>,
    /// Sampling `temperature`.
    pub temperature: Option<f64>,
    /// Nucleus sampling `top_p`.
    pub top_p: Option<f64>,
    /// Top-K sampling `top_k`.
    pub top_k: Option<i64>,
    /// `frequency_penalty`.
    pub frequency_penalty: Option<f64>,
    /// `presence_penalty`.
    pub presence_penalty: Option<f64>,
    /// Deterministic `seed`.
    pub seed: Option<i64>,
    /// Gemini `mediaResolution`.
    pub media_resolution: Option<String>,
    /// OpenAI Chat `stop` strings.
    pub stop: Vec<String>,
    /// Anthropic / Gemini `stop_sequences`.
    pub stop_sequences: Vec<String>,
}

/// Complete turn execution plan produced by intersecting model declarations with turn inputs.
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent tool and thinking switches resolved for one turn"
)]
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTurnPlan {
    /// Whether client function tools and tool history are active.
    pub tool_calling: bool,
    /// Whether historical thinking blocks are replayed; true unless a parameter disables thinking.
    pub thinking_enabled: bool,
    /// Whether Lemma's local `web_search` tool may be offered.
    pub local_web_search: bool,
    /// Whether Lemma's local `web_fetch` tool may be offered.
    pub local_web_fetch: bool,
    /// Static model capabilities forwarded to [`crate::ModelRequest`].
    pub capabilities: ModelCapabilities,
    /// Wire parameters shared by every step of the turn.
    pub wire: ResolvedWireParams,
}

/// Intersects mounted `capabilities` and `specs` with per-turn `turn_params` and `web_search_mode`.
#[must_use]
pub fn resolve_turn_params(
    api_format: ApiFormat,
    capabilities: ModelCapabilities,
    specs: &[ParamSpec],
    turn_params: &TurnParams,
    web_search_mode: WebSearchMode,
) -> ResolvedTurnPlan {
    let mut decoded: BTreeMap<ParamKey, ParamValue> = BTreeMap::new();
    for spec in specs {
        let Some(key) = ParamKey::parse(&spec.key) else {
            continue;
        };
        let candidate = match turn_params {
            TurnParams::ModelDefaults => default_param_value(key, &spec.domain),
            TurnParams::Explicit(map) => map
                .get(&spec.key)
                .and_then(|val| coerce_param_value(val, &spec.domain)),
        };
        if let Some(val) = candidate {
            decoded.insert(key, val);
        }
    }
    derive_turn_plan(api_format, capabilities, specs, &decoded, web_search_mode)
}

fn default_param_value(key: ParamKey, domain: &ParamDomain) -> Option<ParamValue> {
    if matches!(
        key,
        ParamKey::WebSearchContextSize | ParamKey::WebSearchMaxUses
    ) {
        return None;
    }
    match domain {
        ParamDomain::Bool { default_value } => default_value.map(ParamValue::Bool),
        ParamDomain::IntRange {
            min,
            max,
            default_value,
        } => default_value
            .and_then(|v| param_value::clamp_i64(v, *min, *max))
            .map(ParamValue::Int),
        ParamDomain::FloatRange {
            min,
            max,
            default_value,
        } => default_value
            .and_then(|v| param_value::clamp_f64(v, *min, *max))
            .map(ParamValue::Float),
        ParamDomain::Enum {
            values,
            default_value,
        } => default_value
            .as_ref()
            .filter(|d| values.is_empty() || values.contains(d))
            .cloned()
            .map(ParamValue::Str),
        ParamDomain::StringList { .. } => None,
    }
}

fn coerce_param_value(raw: &ParamValue, domain: &ParamDomain) -> Option<ParamValue> {
    match (raw, domain) {
        (ParamValue::Bool(v), ParamDomain::Bool { .. }) => Some(ParamValue::Bool(*v)),
        (ParamValue::Int(v), ParamDomain::IntRange { min, max, .. }) => {
            param_value::clamp_i64(*v, *min, *max).map(ParamValue::Int)
        }
        (ParamValue::Float(v), ParamDomain::FloatRange { min, max, .. }) => {
            param_value::clamp_f64(*v, *min, *max).map(ParamValue::Float)
        }
        (ParamValue::Int(v), ParamDomain::FloatRange { min, max, .. }) => {
            param_value::clamp_f64(*v as f64, *min, *max).map(ParamValue::Float)
        }
        (ParamValue::Str(v), ParamDomain::Enum { values, .. }) => {
            (values.is_empty() || values.contains(v)).then(|| ParamValue::Str(v.clone()))
        }
        (ParamValue::Strings(items), ParamDomain::StringList { max_items }) => {
            let cap = usize::try_from(*max_items).ok().filter(|&n| n >= 1)?;
            let filtered: Vec<String> = items
                .iter()
                .filter(|s| !s.is_empty())
                .take(cap)
                .cloned()
                .collect();
            (!filtered.is_empty()).then_some(ParamValue::Strings(filtered))
        }
        _ => None,
    }
}
