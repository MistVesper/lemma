/// Strongly typed canonical request parameter keys across all API formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParamKey {
    /// `stream`: boolean streaming switch.
    Stream,
    /// `store`: boolean server-side response storage flag.
    Store,
    /// `reasoning_effort`: OpenAI Chat / Responses reasoning effort tier.
    ReasoningEffort,
    /// `reasoning_summary`: OpenAI Responses reasoning summary verbosity.
    ReasoningSummary,
    /// `reasoning_context`: OpenAI Responses reasoning history window.
    ReasoningContext,
    /// `reasoning_mode`: OpenAI Responses reasoning mode (`standard` / `pro`).
    ReasoningMode,
    /// `thinking`: OpenAI Chat (`enabled`/`disabled`) or Anthropic (`adaptive`/`enabled`/`disabled`/`between_tools`) thinking mode.
    Thinking,
    /// `enable_thinking`: Qwen/OpenAI Chat boolean thinking toggle.
    EnableThinking,
    /// `thinking_display`: Anthropic thinking summary visibility (`summarized`/`omitted`).
    ThinkingDisplay,
    /// `thinking_budget_tokens`: Anthropic explicit thinking token budget.
    ThinkingBudgetTokens,
    /// `thinking_level`: Gemini thinking tier (`MINIMAL`..`XHIGH`).
    ThinkingLevel,
    /// `thinking_budget`: Gemini integer thinking token budget (`-1`..`32768`).
    ThinkingBudget,
    /// `include_thoughts`: Gemini boolean flag returning thought parts.
    IncludeThoughts,
    /// `effort`: Anthropic `output_config.effort` tier.
    Effort,
    /// `service_tier`: vendor service tier selector.
    ServiceTier,
    /// `speed`: Anthropic generation speed (`standard`/`fast`).
    Speed,
    /// `verbosity`: OpenAI Chat response verbosity.
    Verbosity,
    /// `text_verbosity`: OpenAI Responses `text.verbosity`.
    TextVerbosity,
    /// `max_completion_tokens`: OpenAI Chat completion token cap.
    MaxCompletionTokens,
    /// `max_tokens`: OpenAI Chat / Anthropic output token cap.
    MaxTokens,
    /// `max_output_tokens`: OpenAI Responses / Gemini output token cap.
    MaxOutputTokens,
    /// `max_tool_calls`: OpenAI Responses per-response tool call cap.
    MaxToolCalls,
    /// `tool_choice`: OpenAI / Anthropic tool invocation policy.
    ToolChoice,
    /// `function_calling_mode`: Gemini function calling policy.
    FunctionCallingMode,
    /// `parallel_tool_calls`: OpenAI boolean parallel tool execution toggle.
    ParallelToolCalls,
    /// `disable_parallel_tool_use`: Anthropic sequential tool call flag.
    DisableParallelToolUse,
    /// `prompt_cache`: OpenAI `prompt_cache_options` enable switch.
    PromptCache,
    /// `prompt_cache_mode`: OpenAI `prompt_cache_options.mode`.
    PromptCacheMode,
    /// `prompt_cache_ttl`: OpenAI `prompt_cache_options.ttl`.
    PromptCacheTtl,
    /// `prompt_cache_retention`: OpenAI `prompt_cache_retention`.
    PromptCacheRetention,
    /// `cache_control`: Anthropic `cache_control` ephemeral switch.
    CacheControl,
    /// `cache_control_ttl`: Anthropic `cache_control.ttl`.
    CacheControlTtl,
    /// `web_search_context_size`: OpenAI built-in web search context size.
    WebSearchContextSize,
    /// `web_search_max_uses`: Anthropic built-in web search `max_uses` cap.
    WebSearchMaxUses,
    /// `temperature`: sampling temperature.
    Temperature,
    /// `top_p`: nucleus sampling threshold.
    TopP,
    /// `top_k`: top-K sampling threshold.
    TopK,
    /// `frequency_penalty`: token repetition frequency penalty.
    FrequencyPenalty,
    /// `presence_penalty`: token presence penalty.
    PresencePenalty,
    /// `seed`: deterministic sampling seed.
    Seed,
    /// `media_resolution`: Gemini media processing resolution.
    MediaResolution,
    /// `stop`: OpenAI Chat stop strings.
    Stop,
    /// `stop_sequences`: Anthropic / Gemini stop sequences.
    StopSequences,
}

impl ParamKey {
    /// Canonical `snake_case` identifier used on the wire and in preset JSON files.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Stream => "stream",
            Self::Store => "store",
            Self::ReasoningEffort => "reasoning_effort",
            Self::ReasoningSummary => "reasoning_summary",
            Self::ReasoningContext => "reasoning_context",
            Self::ReasoningMode => "reasoning_mode",
            Self::Thinking => "thinking",
            Self::EnableThinking => "enable_thinking",
            Self::ThinkingDisplay => "thinking_display",
            Self::ThinkingBudgetTokens => "thinking_budget_tokens",
            Self::ThinkingLevel => "thinking_level",
            Self::ThinkingBudget => "thinking_budget",
            Self::IncludeThoughts => "include_thoughts",
            Self::Effort => "effort",
            Self::ServiceTier => "service_tier",
            Self::Speed => "speed",
            Self::Verbosity => "verbosity",
            Self::TextVerbosity => "text_verbosity",
            Self::MaxCompletionTokens => "max_completion_tokens",
            Self::MaxTokens => "max_tokens",
            Self::MaxOutputTokens => "max_output_tokens",
            Self::MaxToolCalls => "max_tool_calls",
            Self::ToolChoice => "tool_choice",
            Self::FunctionCallingMode => "function_calling_mode",
            Self::ParallelToolCalls => "parallel_tool_calls",
            Self::DisableParallelToolUse => "disable_parallel_tool_use",
            Self::PromptCache => "prompt_cache",
            Self::PromptCacheMode => "prompt_cache_mode",
            Self::PromptCacheTtl => "prompt_cache_ttl",
            Self::PromptCacheRetention => "prompt_cache_retention",
            Self::CacheControl => "cache_control",
            Self::CacheControlTtl => "cache_control_ttl",
            Self::WebSearchContextSize => "web_search_context_size",
            Self::WebSearchMaxUses => "web_search_max_uses",
            Self::Temperature => "temperature",
            Self::TopP => "top_p",
            Self::TopK => "top_k",
            Self::FrequencyPenalty => "frequency_penalty",
            Self::PresencePenalty => "presence_penalty",
            Self::Seed => "seed",
            Self::MediaResolution => "media_resolution",
            Self::Stop => "stop",
            Self::StopSequences => "stop_sequences",
        }
    }

    /// Whether this key controls model reasoning, so a model mounting it is
    /// reasoning-capable.
    #[must_use]
    pub const fn is_reasoning(self) -> bool {
        match self {
            Self::ReasoningEffort
            | Self::ReasoningSummary
            | Self::ReasoningContext
            | Self::ReasoningMode
            | Self::Thinking
            | Self::EnableThinking
            | Self::ThinkingDisplay
            | Self::ThinkingBudgetTokens
            | Self::ThinkingLevel
            | Self::ThinkingBudget
            | Self::IncludeThoughts
            | Self::Effort => true,
            Self::Stream
            | Self::Store
            | Self::ServiceTier
            | Self::Speed
            | Self::Verbosity
            | Self::TextVerbosity
            | Self::MaxCompletionTokens
            | Self::MaxTokens
            | Self::MaxOutputTokens
            | Self::MaxToolCalls
            | Self::ToolChoice
            | Self::FunctionCallingMode
            | Self::ParallelToolCalls
            | Self::DisableParallelToolUse
            | Self::PromptCache
            | Self::PromptCacheMode
            | Self::PromptCacheTtl
            | Self::PromptCacheRetention
            | Self::CacheControl
            | Self::CacheControlTtl
            | Self::WebSearchContextSize
            | Self::WebSearchMaxUses
            | Self::Temperature
            | Self::TopP
            | Self::TopK
            | Self::FrequencyPenalty
            | Self::PresencePenalty
            | Self::Seed
            | Self::MediaResolution
            | Self::Stop
            | Self::StopSequences => false,
        }
    }

    /// Parses a canonical `snake_case` key string; `None` for an unknown key.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "stream" => Some(Self::Stream),
            "store" => Some(Self::Store),
            "reasoning_effort" => Some(Self::ReasoningEffort),
            "reasoning_summary" => Some(Self::ReasoningSummary),
            "reasoning_context" => Some(Self::ReasoningContext),
            "reasoning_mode" => Some(Self::ReasoningMode),
            "thinking" => Some(Self::Thinking),
            "enable_thinking" => Some(Self::EnableThinking),
            "thinking_display" => Some(Self::ThinkingDisplay),
            "thinking_budget_tokens" => Some(Self::ThinkingBudgetTokens),
            "thinking_level" => Some(Self::ThinkingLevel),
            "thinking_budget" => Some(Self::ThinkingBudget),
            "include_thoughts" => Some(Self::IncludeThoughts),
            "effort" => Some(Self::Effort),
            "service_tier" => Some(Self::ServiceTier),
            "speed" => Some(Self::Speed),
            "verbosity" => Some(Self::Verbosity),
            "text_verbosity" => Some(Self::TextVerbosity),
            "max_completion_tokens" => Some(Self::MaxCompletionTokens),
            "max_tokens" => Some(Self::MaxTokens),
            "max_output_tokens" => Some(Self::MaxOutputTokens),
            "max_tool_calls" => Some(Self::MaxToolCalls),
            "tool_choice" => Some(Self::ToolChoice),
            "function_calling_mode" => Some(Self::FunctionCallingMode),
            "parallel_tool_calls" => Some(Self::ParallelToolCalls),
            "disable_parallel_tool_use" => Some(Self::DisableParallelToolUse),
            "prompt_cache" => Some(Self::PromptCache),
            "prompt_cache_mode" => Some(Self::PromptCacheMode),
            "prompt_cache_ttl" => Some(Self::PromptCacheTtl),
            "prompt_cache_retention" => Some(Self::PromptCacheRetention),
            "cache_control" => Some(Self::CacheControl),
            "cache_control_ttl" => Some(Self::CacheControlTtl),
            "web_search_context_size" => Some(Self::WebSearchContextSize),
            "web_search_max_uses" => Some(Self::WebSearchMaxUses),
            "temperature" => Some(Self::Temperature),
            "top_p" => Some(Self::TopP),
            "top_k" => Some(Self::TopK),
            "frequency_penalty" => Some(Self::FrequencyPenalty),
            "presence_penalty" => Some(Self::PresencePenalty),
            "seed" => Some(Self::Seed),
            "media_resolution" => Some(Self::MediaResolution),
            "stop" => Some(Self::Stop),
            "stop_sequences" => Some(Self::StopSequences),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::param_catalog_data::PARAM_CATALOG;

    use super::ParamKey;

    #[test]
    fn every_catalog_key_parses_from_its_canonical_string() {
        for entry in PARAM_CATALOG {
            let key = entry.key.as_str();
            assert_eq!(ParamKey::parse(key), Some(entry.key), "{key}");
        }
        assert_eq!(ParamKey::parse("nonexistent"), None, "unknown key");
    }
}
