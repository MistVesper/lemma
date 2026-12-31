use std::collections::BTreeMap;

use lemma_core::{
    ApiFormat, BuiltinWebSearch, CapabilityKey, ParamDomain, ParamKey, ParamSpec, ParamValue,
    WebSearchMode,
};

use crate::param_resolve::{
    BuiltinWebSearchWire, CacheControlWire, PromptCacheWire, ResolvedTurnPlan, ResolvedWireParams,
};
use crate::param_value;

pub(crate) fn derive_turn_plan(
    api_format: ApiFormat,
    capabilities: &[CapabilityKey],
    specs: &[ParamSpec],
    decoded: &BTreeMap<ParamKey, ParamValue>,
    web_search_mode: WebSearchMode,
) -> ResolvedTurnPlan {
    let mut wire = ResolvedWireParams::default();
    let mut prompt_cache_on = false;
    let mut prompt_cache_mode = None;
    let mut prompt_cache_ttl = None;
    let mut cache_control_on = false;
    let mut cache_control_ttl = None;
    let mut explicit_ws_ctx = None;
    let mut explicit_ws_max_uses = None;

    for (&key, val) in decoded {
        match key {
            ParamKey::Stream => wire.stream = param_value::as_bool(val),
            ParamKey::Store => wire.store = param_value::as_bool(val),
            ParamKey::ReasoningEffort => wire.reasoning_effort = param_value::as_str(val),
            ParamKey::ReasoningSummary => wire.reasoning_summary = param_value::as_str(val),
            ParamKey::ReasoningContext => wire.reasoning_context = param_value::as_str(val),
            ParamKey::ReasoningMode => wire.reasoning_mode = param_value::as_str(val),
            ParamKey::Thinking => wire.thinking = param_value::as_str(val),
            ParamKey::EnableThinking => wire.enable_thinking = param_value::as_bool(val),
            ParamKey::ThinkingDisplay => wire.thinking_display = param_value::as_str(val),
            ParamKey::ThinkingBudgetTokens => {
                wire.thinking_budget_tokens = param_value::as_int(val);
            }
            ParamKey::ThinkingLevel => wire.thinking_level = param_value::as_str(val),
            ParamKey::ThinkingBudget => wire.thinking_budget = param_value::as_int(val),
            ParamKey::IncludeThoughts => wire.include_thoughts = param_value::as_bool(val),
            ParamKey::Effort => wire.effort = param_value::as_str(val),
            ParamKey::ServiceTier => wire.service_tier = param_value::as_str(val),
            ParamKey::Speed => wire.speed = param_value::as_str(val),
            ParamKey::Verbosity => wire.verbosity = param_value::as_str(val),
            ParamKey::TextVerbosity => wire.text_verbosity = param_value::as_str(val),
            ParamKey::MaxCompletionTokens => {
                wire.max_completion_tokens = param_value::as_pos_int(val);
            }
            ParamKey::MaxTokens => wire.max_tokens = param_value::as_pos_int(val),
            ParamKey::MaxOutputTokens => wire.max_output_tokens = param_value::as_pos_int(val),
            ParamKey::MaxToolCalls => wire.max_tool_calls = param_value::as_pos_int(val),
            ParamKey::ToolChoice => wire.tool_choice = param_value::as_str(val),
            ParamKey::FunctionCallingMode => wire.function_calling_mode = param_value::as_str(val),
            ParamKey::ParallelToolCalls => wire.parallel_tool_calls = param_value::as_bool(val),
            ParamKey::DisableParallelToolUse => {
                wire.disable_parallel_tool_use = param_value::as_bool(val);
            }
            ParamKey::PromptCache => prompt_cache_on = param_value::as_bool(val) == Some(true),
            ParamKey::PromptCacheMode => prompt_cache_mode = param_value::as_str(val),
            ParamKey::PromptCacheTtl => prompt_cache_ttl = param_value::as_str(val),
            ParamKey::PromptCacheRetention => {
                wire.prompt_cache_retention = param_value::as_str(val);
            }
            ParamKey::CacheControl => cache_control_on = param_value::as_bool(val) == Some(true),
            ParamKey::CacheControlTtl => cache_control_ttl = param_value::as_str(val),
            ParamKey::WebSearchContextSize => explicit_ws_ctx = param_value::as_str(val),
            ParamKey::WebSearchMaxUses => explicit_ws_max_uses = param_value::as_pos_int(val),
            ParamKey::Temperature => wire.temperature = param_value::as_float(val),
            ParamKey::TopP => wire.top_p = param_value::as_float(val),
            ParamKey::TopK => wire.top_k = param_value::as_pos_int(val),
            ParamKey::FrequencyPenalty => wire.frequency_penalty = param_value::as_float(val),
            ParamKey::PresencePenalty => wire.presence_penalty = param_value::as_float(val),
            ParamKey::Seed => wire.seed = param_value::as_int(val),
            ParamKey::MediaResolution => wire.media_resolution = param_value::as_str(val),
            ParamKey::Stop => wire.stop = param_value::as_strings(val),
            ParamKey::StopSequences => wire.stop_sequences = param_value::as_strings(val),
        }
    }

    if prompt_cache_on {
        wire.prompt_cache = Some(PromptCacheWire {
            mode: prompt_cache_mode,
            ttl: prompt_cache_ttl,
        });
    }
    if cache_control_on {
        wire.cache_control = Some(CacheControlWire {
            ttl: cache_control_ttl,
        });
    }

    if api_format == ApiFormat::AnthropicMessages {
        if matches!(wire.thinking.as_deref(), Some("disabled" | "between_tools")) {
            wire.thinking_display = None;
        }
        if wire.thinking.as_deref() != Some("enabled") {
            wire.thinking_budget_tokens = None;
        }
        if wire.tool_choice.as_deref() == Some("any") && sends_anthropic_thinking(&wire) {
            wire.tool_choice = Some("auto".to_owned());
        }
    }
    if api_format == ApiFormat::GoogleGenerativeAi && wire.thinking_level.is_some() {
        wire.thinking_budget = None;
    }

    wire.builtin_web_search = derive_builtin_web_search(
        api_format,
        capabilities,
        specs,
        web_search_mode,
        explicit_ws_ctx,
        explicit_ws_max_uses,
    );

    let (builtin_search, builtin_fetch) = match &wire.builtin_web_search {
        Some(BuiltinWebSearchWire::Openai { .. }) => {
            (true, api_format == ApiFormat::OpenAiResponses)
        }
        Some(BuiltinWebSearchWire::Anthropic { .. } | BuiltinWebSearchWire::Glm) => (true, false),
        Some(BuiltinWebSearchWire::DeepSeek) => (true, true),
        Some(BuiltinWebSearchWire::Gemini {
            google_search,
            url_context,
        }) => (*google_search, *url_context),
        None => (false, false),
    };

    let allow_local_search = web_search_mode == WebSearchMode::Tool;
    let allow_local_fetch = web_search_mode != WebSearchMode::Off;
    let thinking_enabled = !disables_thinking(&wire);

    ResolvedTurnPlan {
        tool_calling: capabilities.contains(&CapabilityKey::Tools),
        thinking_enabled,
        local_web_search: allow_local_search && !builtin_search,
        local_web_fetch: allow_local_fetch && !builtin_fetch,
        capabilities: capabilities.to_vec(),
        wire,
    }
}

/// The built-in web search a model mounts, configured with the defaults of `specs`.
fn mounted_builtin_web_search(
    api_format: ApiFormat,
    capabilities: &[CapabilityKey],
    specs: &[ParamSpec],
) -> Option<BuiltinWebSearchWire> {
    let search = lemma_core::builtin_web_search(api_format, capabilities, specs)?;
    Some(match search {
        BuiltinWebSearch::OpenAi => BuiltinWebSearchWire::Openai {
            context_size: enum_default(specs, ParamKey::WebSearchContextSize),
        },
        BuiltinWebSearch::Anthropic => BuiltinWebSearchWire::Anthropic {
            max_uses: int_default(specs, ParamKey::WebSearchMaxUses),
        },
        BuiltinWebSearch::DeepSeek => BuiltinWebSearchWire::DeepSeek,
        BuiltinWebSearch::Glm => BuiltinWebSearchWire::Glm,
        BuiltinWebSearch::Gemini => BuiltinWebSearchWire::Gemini {
            google_search: capabilities.contains(&CapabilityKey::GoogleSearch),
            url_context: capabilities.contains(&CapabilityKey::UrlContext),
        },
    })
}

fn derive_builtin_web_search(
    api_format: ApiFormat,
    capabilities: &[CapabilityKey],
    specs: &[ParamSpec],
    mode: WebSearchMode,
    explicit_ctx: Option<String>,
    explicit_max_uses: Option<i64>,
) -> Option<BuiltinWebSearchWire> {
    if mode != WebSearchMode::Builtin {
        return None;
    }
    let search = mounted_builtin_web_search(api_format, capabilities, specs)?;
    Some(match search {
        BuiltinWebSearchWire::Openai { context_size } => BuiltinWebSearchWire::Openai {
            context_size: explicit_ctx.or(context_size),
        },
        BuiltinWebSearchWire::Anthropic { max_uses } => BuiltinWebSearchWire::Anthropic {
            max_uses: explicit_max_uses.or(max_uses),
        },
        BuiltinWebSearchWire::DeepSeek
        | BuiltinWebSearchWire::Glm
        | BuiltinWebSearchWire::Gemini { .. } => search,
    })
}

/// Whether an Anthropic request turns thinking on, which rules out a forced tool call.
fn sends_anthropic_thinking(wire: &ResolvedWireParams) -> bool {
    match wire.thinking.as_deref() {
        Some(kind) => matches!(kind, "enabled" | "adaptive"),
        None => wire.thinking_display.is_some(),
    }
}

fn disables_thinking(wire: &ResolvedWireParams) -> bool {
    wire.thinking.as_deref() == Some("disabled")
        || wire.enable_thinking == Some(false)
        || wire.reasoning_effort.as_deref() == Some("none")
        || wire.thinking_budget == Some(0)
}

fn enum_default(specs: &[ParamSpec], key: ParamKey) -> Option<String> {
    specs
        .iter()
        .find(|s| s.key == key.as_str())
        .and_then(|s| match &s.domain {
            ParamDomain::Enum { default_value, .. } => default_value.clone(),
            _ => None,
        })
}

fn int_default(specs: &[ParamSpec], key: ParamKey) -> Option<i64> {
    specs
        .iter()
        .find(|s| s.key == key.as_str())
        .and_then(|s| match &s.domain {
            ParamDomain::IntRange {
                min,
                max,
                default_value,
            } => default_value
                .and_then(|v| param_value::clamp_i64(v, *min, *max))
                .filter(|&v| v >= 1),
            _ => None,
        })
}
