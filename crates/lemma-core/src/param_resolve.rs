use std::collections::BTreeMap;

use crate::endpoint::ApiFormat;
use crate::model_param::{
    ModelCapabilities, ParamDomain, ParamSpec, ParamValue, TurnParams, WebSearchMode, clamp_f64,
    clamp_i64,
};
use crate::param_derive::derive_turn_plan;
use crate::param_key::ParamKey;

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

/// Concrete wire parameters emitted by an adapter on one step.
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
    /// Step-resolved OpenAI / Anthropic `tool_choice`.
    pub tool_choice: Option<String>,
    /// Step-resolved Gemini `functionCallingConfig.mode`.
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

/// Step-parameter factory holding turn-invariant resolved parameters before per-step `tool_choice` projection.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StepParams {
    pub(crate) api_format: Option<ApiFormat>,
    pub(crate) base: ResolvedWireParams,
    pub(crate) raw_tool_choice: Option<String>,
    pub(crate) raw_function_calling_mode: Option<String>,
}

impl StepParams {
    /// Projects wire parameters for zero-based `step` within a user turn.
    #[must_use]
    pub fn for_step(&self, step: u32) -> ResolvedWireParams {
        let mut out = self.base.clone();
        out.tool_choice =
            resolve_step_tool_choice(self.api_format, self.raw_tool_choice.as_deref(), &out, step);
        out.function_calling_mode = match (self.raw_function_calling_mode.as_deref(), step) {
            (Some("ANY_FIRST_STEP"), 0) => Some("ANY".to_owned()),
            (Some("ANY_FIRST_STEP"), _) => None,
            (Some(mode), _) => Some(mode.to_owned()),
            (None, _) => None,
        };
        out
    }
}

/// Complete turn execution plan produced by intersecting model declarations with turn inputs.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTurnPlan {
    /// Whether client function tools and tool history are active.
    pub tool_calling: bool,
    /// Whether historical thinking blocks may be replayed in context.
    pub thinking_enabled: bool,
    /// Whether Lemma's local `web_search` tool may be offered.
    pub local_web_search: bool,
    /// Whether Lemma's local `web_fetch` tool may be offered.
    pub local_web_fetch: bool,
    /// Static model capabilities forwarded to [`crate::ModelRequest`].
    pub capabilities: ModelCapabilities,
    /// Per-step wire parameter factory.
    pub step_params: StepParams,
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
            .and_then(|v| clamp_i64(v, *min, *max))
            .map(ParamValue::Int),
        ParamDomain::FloatRange {
            min,
            max,
            default_value,
        } => default_value
            .and_then(|v| clamp_f64(v, *min, *max))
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

pub(crate) fn coerce_param_value(raw: &ParamValue, domain: &ParamDomain) -> Option<ParamValue> {
    match (raw, domain) {
        (ParamValue::Bool(v), ParamDomain::Bool { .. }) => Some(ParamValue::Bool(*v)),
        (ParamValue::Int(v), ParamDomain::IntRange { min, max, .. }) => {
            clamp_i64(*v, *min, *max).map(ParamValue::Int)
        }
        (ParamValue::Float(v), ParamDomain::FloatRange { min, max, .. }) => {
            clamp_f64(*v, *min, *max).map(ParamValue::Float)
        }
        (ParamValue::Int(v), ParamDomain::FloatRange { min, max, .. }) => {
            clamp_f64(*v as f64, *min, *max).map(ParamValue::Float)
        }
        (ParamValue::Str(v), ParamDomain::Enum { values, .. }) => {
            (values.is_empty() || values.contains(v)).then(|| ParamValue::Str(v.clone()))
        }
        (ParamValue::Strings(items), ParamDomain::StringList { max_items }) => {
            let cap = (*max_items).max(1) as usize;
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

fn resolve_step_tool_choice(
    api_format: Option<ApiFormat>,
    raw: Option<&str>,
    wire: &ResolvedWireParams,
    step: u32,
) -> Option<String> {
    let projected = match (raw?, step) {
        ("required_first_step", 0) => "required",
        ("any_first_step", 0) => "any",
        ("required_first_step" | "any_first_step", _) => return None,
        (other, _) => other,
    };
    let anthropic_thinking = matches!(wire.thinking.as_deref(), Some("enabled" | "adaptive"))
        || (wire.thinking.is_none() && wire.thinking_display.is_some());
    if api_format == Some(ApiFormat::AnthropicMessages) && projected == "any" && anthropic_thinking
    {
        return Some("auto".to_owned());
    }
    Some(projected.to_owned())
}
