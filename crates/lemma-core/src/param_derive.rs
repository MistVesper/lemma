use std::collections::{BTreeMap, HashSet};

use crate::endpoint::ApiFormat;
use crate::model_param::{
    ModelCapabilities, ParamDomain, ParamSpec, ParamValue, WebSearchMode, clamp_i64,
};
use crate::param_key::ParamKey;
use crate::param_resolve::{
    BuiltinWebSearchWire, CacheControlWire, PromptCacheWire, ResolvedTurnPlan, ResolvedWireParams,
    StepParams,
};

pub(crate) fn derive_turn_plan(
    api_format: ApiFormat,
    capabilities: ModelCapabilities,
    specs: &[ParamSpec],
    decoded: &BTreeMap<ParamKey, ParamValue>,
    web_search_mode: WebSearchMode,
) -> ResolvedTurnPlan {
    let mounted: HashSet<ParamKey> = specs
        .iter()
        .filter_map(|s| ParamKey::parse(&s.key))
        .collect();
    let mut wire = ResolvedWireParams::default();
    let mut raw_tool_choice = None;
    let mut raw_function_calling_mode = None;
    let mut prompt_cache_on = false;
    let mut prompt_cache_mode = None;
    let mut prompt_cache_ttl = None;
    let mut cache_control_on = false;
    let mut cache_control_ttl = None;
    let mut explicit_ws_ctx = None;
    let mut explicit_ws_max_uses = None;

    for (&key, val) in decoded {
        match key {
            ParamKey::Stream => wire.stream = val.as_bool(),
            ParamKey::Store => wire.store = val.as_bool(),
            ParamKey::ReasoningEffort => wire.reasoning_effort = val.as_str(),
            ParamKey::ReasoningSummary => wire.reasoning_summary = val.as_str(),
            ParamKey::ReasoningContext => wire.reasoning_context = val.as_str(),
            ParamKey::ReasoningMode => wire.reasoning_mode = val.as_str(),
            ParamKey::Thinking => wire.thinking = val.as_str(),
            ParamKey::EnableThinking => wire.enable_thinking = val.as_bool(),
            ParamKey::ThinkingDisplay => wire.thinking_display = val.as_str(),
            ParamKey::ThinkingBudgetTokens => wire.thinking_budget_tokens = val.as_int(),
            ParamKey::ThinkingLevel => wire.thinking_level = val.as_str(),
            ParamKey::ThinkingBudget => wire.thinking_budget = val.as_int(),
            ParamKey::IncludeThoughts => wire.include_thoughts = val.as_bool(),
            ParamKey::Effort => wire.effort = val.as_str(),
            ParamKey::ServiceTier => wire.service_tier = val.as_str(),
            ParamKey::Speed => wire.speed = val.as_str(),
            ParamKey::Verbosity => wire.verbosity = val.as_str(),
            ParamKey::TextVerbosity => wire.text_verbosity = val.as_str(),
            ParamKey::MaxCompletionTokens => wire.max_completion_tokens = val.as_pos_int(),
            ParamKey::MaxTokens => wire.max_tokens = val.as_pos_int(),
            ParamKey::MaxOutputTokens => wire.max_output_tokens = val.as_pos_int(),
            ParamKey::MaxToolCalls => wire.max_tool_calls = val.as_pos_int(),
            ParamKey::ToolChoice => raw_tool_choice = val.as_str(),
            ParamKey::FunctionCallingMode => raw_function_calling_mode = val.as_str(),
            ParamKey::ParallelToolCalls => wire.parallel_tool_calls = val.as_bool(),
            ParamKey::DisableParallelToolUse => wire.disable_parallel_tool_use = val.as_bool(),
            ParamKey::PromptCache => prompt_cache_on = val.as_bool() == Some(true),
            ParamKey::PromptCacheMode => prompt_cache_mode = val.as_str(),
            ParamKey::PromptCacheTtl => prompt_cache_ttl = val.as_str(),
            ParamKey::PromptCacheRetention => wire.prompt_cache_retention = val.as_str(),
            ParamKey::CacheControl => cache_control_on = val.as_bool() == Some(true),
            ParamKey::CacheControlTtl => cache_control_ttl = val.as_str(),
            ParamKey::WebSearchContextSize => explicit_ws_ctx = val.as_str(),
            ParamKey::WebSearchMaxUses => explicit_ws_max_uses = val.as_pos_int(),
            ParamKey::Temperature => wire.temperature = val.as_float(),
            ParamKey::TopP => wire.top_p = val.as_float(),
            ParamKey::TopK => wire.top_k = val.as_pos_int(),
            ParamKey::FrequencyPenalty => wire.frequency_penalty = val.as_float(),
            ParamKey::PresencePenalty => wire.presence_penalty = val.as_float(),
            ParamKey::Seed => wire.seed = val.as_int(),
            ParamKey::MediaResolution => wire.media_resolution = val.as_str(),
            ParamKey::Stop => wire.stop = val.as_list(),
            ParamKey::StopSequences => wire.stop_sequences = val.as_list(),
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

    if api_format == ApiFormat::Anthropic {
        if matches!(wire.thinking.as_deref(), Some("disabled" | "between_tools")) {
            wire.thinking_display = None;
        }
        if wire.thinking.as_deref() != Some("enabled") {
            wire.thinking_budget_tokens = None;
        }
    }
    if api_format == ApiFormat::Gemini && wire.thinking_level.is_some() {
        wire.thinking_budget = None;
    }

    wire.builtin_web_search = derive_builtin_web_search(
        api_format,
        capabilities,
        specs,
        &mounted,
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

    let allow_local_search =
        !matches!(web_search_mode, WebSearchMode::Off | WebSearchMode::Builtin);
    let allow_local_fetch = web_search_mode != WebSearchMode::Off;
    let thinking_enabled = derive_thinking_enabled(api_format, capabilities, &mounted, &wire);

    ResolvedTurnPlan {
        tool_calling: capabilities.tools,
        thinking_enabled,
        local_web_search: allow_local_search && !builtin_search,
        local_web_fetch: allow_local_fetch && !builtin_fetch,
        capabilities,
        step_params: StepParams {
            api_format: Some(api_format),
            base: wire,
            raw_tool_choice,
            raw_function_calling_mode,
        },
    }
}

fn derive_builtin_web_search(
    api_format: ApiFormat,
    capabilities: ModelCapabilities,
    specs: &[ParamSpec],
    mounted: &HashSet<ParamKey>,
    mode: WebSearchMode,
    explicit_ctx: Option<String>,
    explicit_max_uses: Option<i64>,
) -> Option<BuiltinWebSearchWire> {
    if mode != WebSearchMode::Builtin {
        return None;
    }
    match api_format {
        ApiFormat::OpenAiCompatible => {
            if mounted.contains(&ParamKey::WebSearchContextSize) {
                let context_size =
                    explicit_ctx.or_else(|| enum_default(specs, ParamKey::WebSearchContextSize));
                Some(BuiltinWebSearchWire::Openai { context_size })
            } else if capabilities.deepseek_web_search {
                Some(BuiltinWebSearchWire::DeepSeek)
            } else if capabilities.glm_web_search {
                Some(BuiltinWebSearchWire::Glm)
            } else {
                None
            }
        }
        ApiFormat::OpenAiResponses => {
            mounted.contains(&ParamKey::WebSearchContextSize).then(|| {
                BuiltinWebSearchWire::Openai {
                    context_size: explicit_ctx
                        .or_else(|| enum_default(specs, ParamKey::WebSearchContextSize)),
                }
            })
        }
        ApiFormat::Anthropic => {
            if mounted.contains(&ParamKey::WebSearchMaxUses) {
                let max_uses =
                    explicit_max_uses.or_else(|| int_default(specs, ParamKey::WebSearchMaxUses));
                Some(BuiltinWebSearchWire::Anthropic { max_uses })
            } else if capabilities.deepseek_web_search {
                Some(BuiltinWebSearchWire::DeepSeek)
            } else {
                None
            }
        }
        ApiFormat::Gemini => (capabilities.google_search || capabilities.url_context).then_some(
            BuiltinWebSearchWire::Gemini {
                google_search: capabilities.google_search,
                url_context: capabilities.url_context,
            },
        ),
    }
}

fn derive_thinking_enabled(
    api_format: ApiFormat,
    capabilities: ModelCapabilities,
    mounted: &HashSet<ParamKey>,
    wire: &ResolvedWireParams,
) -> bool {
    match api_format {
        ApiFormat::OpenAiCompatible => {
            let has = mounted.contains(&ParamKey::ReasoningEffort)
                || mounted.contains(&ParamKey::Thinking)
                || mounted.contains(&ParamKey::EnableThinking);
            let disabled = wire.reasoning_effort.as_deref() == Some("none")
                || wire.thinking.as_deref() == Some("disabled")
                || wire.enable_thinking == Some(false);
            has && !disabled
        }
        ApiFormat::OpenAiResponses => {
            let has = capabilities.encrypted_reasoning
                || mounted.contains(&ParamKey::ReasoningEffort)
                || mounted.contains(&ParamKey::ReasoningSummary)
                || mounted.contains(&ParamKey::ReasoningContext)
                || mounted.contains(&ParamKey::ReasoningMode);
            let disabled = wire.reasoning_effort.as_deref() == Some("none");
            has && !disabled
        }
        ApiFormat::Anthropic => {
            let has = mounted.contains(&ParamKey::Thinking)
                || mounted.contains(&ParamKey::Effort)
                || mounted.contains(&ParamKey::ThinkingDisplay)
                || mounted.contains(&ParamKey::ThinkingBudgetTokens);
            has && wire.thinking.as_deref() != Some("disabled")
        }
        ApiFormat::Gemini => {
            let has = mounted.contains(&ParamKey::ThinkingLevel)
                || mounted.contains(&ParamKey::ThinkingBudget)
                || mounted.contains(&ParamKey::IncludeThoughts);
            let disabled = wire.thinking_level.is_none() && wire.thinking_budget == Some(0);
            has && !disabled
        }
    }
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
                .and_then(|v| clamp_i64(v, *min, *max))
                .filter(|&v| v >= 1),
            _ => None,
        })
}
