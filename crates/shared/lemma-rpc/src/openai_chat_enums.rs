use lemma_model::{
    OpenaiPromptCacheMode, OpenaiPromptCacheRetention, OpenaiPromptCacheTtl, OpenaiReasoningEffort,
    OpenaiSearchContextSize, OpenaiServiceTier, OpenaiThinkingType, OpenaiToolChoice,
    OpenaiVerbosity, WebSearchMode,
};
use lemma_proto::lemma::v1;

pub(crate) fn effort_from_proto(v: v1::OpenaiReasoningEffort) -> Option<OpenaiReasoningEffort> {
    match v {
        v1::OpenaiReasoningEffort::None => Some(OpenaiReasoningEffort::None),
        v1::OpenaiReasoningEffort::Minimal => Some(OpenaiReasoningEffort::Minimal),
        v1::OpenaiReasoningEffort::Low => Some(OpenaiReasoningEffort::Low),
        v1::OpenaiReasoningEffort::Medium => Some(OpenaiReasoningEffort::Medium),
        v1::OpenaiReasoningEffort::High => Some(OpenaiReasoningEffort::High),
        v1::OpenaiReasoningEffort::Xhigh => Some(OpenaiReasoningEffort::Xhigh),
        v1::OpenaiReasoningEffort::Max => Some(OpenaiReasoningEffort::Max),
        v1::OpenaiReasoningEffort::Unspecified => None,
    }
}

pub(crate) fn effort_to_proto(v: OpenaiReasoningEffort) -> v1::OpenaiReasoningEffort {
    match v {
        OpenaiReasoningEffort::None => v1::OpenaiReasoningEffort::None,
        OpenaiReasoningEffort::Minimal => v1::OpenaiReasoningEffort::Minimal,
        OpenaiReasoningEffort::Low => v1::OpenaiReasoningEffort::Low,
        OpenaiReasoningEffort::Medium => v1::OpenaiReasoningEffort::Medium,
        OpenaiReasoningEffort::High => v1::OpenaiReasoningEffort::High,
        OpenaiReasoningEffort::Xhigh => v1::OpenaiReasoningEffort::Xhigh,
        OpenaiReasoningEffort::Max => v1::OpenaiReasoningEffort::Max,
    }
}

pub(crate) fn thinking_from_proto(v: v1::OpenaiThinkingType) -> Option<OpenaiThinkingType> {
    match v {
        v1::OpenaiThinkingType::Enabled => Some(OpenaiThinkingType::Enabled),
        v1::OpenaiThinkingType::Disabled => Some(OpenaiThinkingType::Disabled),
        v1::OpenaiThinkingType::Unspecified => None,
    }
}

pub(crate) fn thinking_to_proto(v: OpenaiThinkingType) -> v1::OpenaiThinkingType {
    match v {
        OpenaiThinkingType::Enabled => v1::OpenaiThinkingType::Enabled,
        OpenaiThinkingType::Disabled => v1::OpenaiThinkingType::Disabled,
    }
}

pub(crate) fn tier_from_proto(v: v1::OpenaiServiceTier) -> Option<OpenaiServiceTier> {
    match v {
        v1::OpenaiServiceTier::Auto => Some(OpenaiServiceTier::Auto),
        v1::OpenaiServiceTier::Default => Some(OpenaiServiceTier::Default),
        v1::OpenaiServiceTier::Flex => Some(OpenaiServiceTier::Flex),
        v1::OpenaiServiceTier::Scale => Some(OpenaiServiceTier::Scale),
        v1::OpenaiServiceTier::Priority => Some(OpenaiServiceTier::Priority),
        v1::OpenaiServiceTier::Fast => Some(OpenaiServiceTier::Fast),
        v1::OpenaiServiceTier::Unspecified => None,
    }
}

pub(crate) fn tier_to_proto(v: OpenaiServiceTier) -> v1::OpenaiServiceTier {
    match v {
        OpenaiServiceTier::Auto => v1::OpenaiServiceTier::Auto,
        OpenaiServiceTier::Default => v1::OpenaiServiceTier::Default,
        OpenaiServiceTier::Flex => v1::OpenaiServiceTier::Flex,
        OpenaiServiceTier::Scale => v1::OpenaiServiceTier::Scale,
        OpenaiServiceTier::Priority => v1::OpenaiServiceTier::Priority,
        OpenaiServiceTier::Fast => v1::OpenaiServiceTier::Fast,
    }
}

pub(crate) fn context_size_from_proto(
    v: v1::OpenaiSearchContextSize,
) -> Option<OpenaiSearchContextSize> {
    match v {
        v1::OpenaiSearchContextSize::Low => Some(OpenaiSearchContextSize::Low),
        v1::OpenaiSearchContextSize::Medium => Some(OpenaiSearchContextSize::Medium),
        v1::OpenaiSearchContextSize::High => Some(OpenaiSearchContextSize::High),
        v1::OpenaiSearchContextSize::Unspecified => None,
    }
}

pub(crate) fn context_size_to_proto(v: OpenaiSearchContextSize) -> v1::OpenaiSearchContextSize {
    match v {
        OpenaiSearchContextSize::Low => v1::OpenaiSearchContextSize::Low,
        OpenaiSearchContextSize::Medium => v1::OpenaiSearchContextSize::Medium,
        OpenaiSearchContextSize::High => v1::OpenaiSearchContextSize::High,
    }
}

pub(crate) fn verbosity_from_proto(v: v1::OpenaiVerbosity) -> Option<OpenaiVerbosity> {
    match v {
        v1::OpenaiVerbosity::Low => Some(OpenaiVerbosity::Low),
        v1::OpenaiVerbosity::Medium => Some(OpenaiVerbosity::Medium),
        v1::OpenaiVerbosity::High => Some(OpenaiVerbosity::High),
        v1::OpenaiVerbosity::Unspecified => None,
    }
}

pub(crate) fn verbosity_to_proto(v: OpenaiVerbosity) -> v1::OpenaiVerbosity {
    match v {
        OpenaiVerbosity::Low => v1::OpenaiVerbosity::Low,
        OpenaiVerbosity::Medium => v1::OpenaiVerbosity::Medium,
        OpenaiVerbosity::High => v1::OpenaiVerbosity::High,
    }
}

pub(crate) fn cache_mode_from_proto(v: v1::OpenaiPromptCacheMode) -> Option<OpenaiPromptCacheMode> {
    match v {
        v1::OpenaiPromptCacheMode::Implicit => Some(OpenaiPromptCacheMode::Implicit),
        v1::OpenaiPromptCacheMode::Explicit => Some(OpenaiPromptCacheMode::Explicit),
        v1::OpenaiPromptCacheMode::Unspecified => None,
    }
}

pub(crate) fn cache_mode_to_proto(v: OpenaiPromptCacheMode) -> v1::OpenaiPromptCacheMode {
    match v {
        OpenaiPromptCacheMode::Implicit => v1::OpenaiPromptCacheMode::Implicit,
        OpenaiPromptCacheMode::Explicit => v1::OpenaiPromptCacheMode::Explicit,
    }
}

pub(crate) fn cache_ttl_from_proto(v: v1::OpenaiPromptCacheTtl) -> Option<OpenaiPromptCacheTtl> {
    match v {
        v1::OpenaiPromptCacheTtl::OPENAI_PROMPT_CACHE_TTL_30M => Some(OpenaiPromptCacheTtl::M30),
        v1::OpenaiPromptCacheTtl::OPENAI_PROMPT_CACHE_TTL_UNSPECIFIED => None,
    }
}

pub(crate) fn cache_ttl_to_proto(v: OpenaiPromptCacheTtl) -> v1::OpenaiPromptCacheTtl {
    match v {
        OpenaiPromptCacheTtl::M30 => v1::OpenaiPromptCacheTtl::OPENAI_PROMPT_CACHE_TTL_30M,
    }
}

pub(crate) fn retention_from_proto(
    v: v1::OpenaiPromptCacheRetention,
) -> Option<OpenaiPromptCacheRetention> {
    match v {
        v1::OpenaiPromptCacheRetention::OPENAI_PROMPT_CACHE_RETENTION_IN_MEMORY => {
            Some(OpenaiPromptCacheRetention::InMemory)
        }
        v1::OpenaiPromptCacheRetention::OPENAI_PROMPT_CACHE_RETENTION_24H => {
            Some(OpenaiPromptCacheRetention::H24)
        }
        v1::OpenaiPromptCacheRetention::OPENAI_PROMPT_CACHE_RETENTION_UNSPECIFIED => None,
    }
}

pub(crate) fn retention_to_proto(v: OpenaiPromptCacheRetention) -> v1::OpenaiPromptCacheRetention {
    match v {
        OpenaiPromptCacheRetention::InMemory => {
            v1::OpenaiPromptCacheRetention::OPENAI_PROMPT_CACHE_RETENTION_IN_MEMORY
        }
        OpenaiPromptCacheRetention::H24 => {
            v1::OpenaiPromptCacheRetention::OPENAI_PROMPT_CACHE_RETENTION_24H
        }
    }
}

pub(crate) fn tool_choice_from_proto(v: v1::OpenaiToolChoice) -> Option<OpenaiToolChoice> {
    match v {
        v1::OpenaiToolChoice::Auto => Some(OpenaiToolChoice::Auto),
        v1::OpenaiToolChoice::None => Some(OpenaiToolChoice::None),
        v1::OpenaiToolChoice::Required => Some(OpenaiToolChoice::Required),
        v1::OpenaiToolChoice::RequiredFirstStep => Some(OpenaiToolChoice::RequiredFirstStep),
        v1::OpenaiToolChoice::Unspecified => None,
    }
}

pub(crate) fn tool_choice_to_proto(v: OpenaiToolChoice) -> v1::OpenaiToolChoice {
    match v {
        OpenaiToolChoice::Auto => v1::OpenaiToolChoice::Auto,
        OpenaiToolChoice::None => v1::OpenaiToolChoice::None,
        OpenaiToolChoice::Required => v1::OpenaiToolChoice::Required,
        OpenaiToolChoice::RequiredFirstStep => v1::OpenaiToolChoice::RequiredFirstStep,
    }
}

pub(crate) fn web_search_mode_from_proto(mode: Option<v1::WebSearchMode>) -> WebSearchMode {
    match mode {
        Some(v1::WebSearchMode::Off) => WebSearchMode::Off,
        Some(v1::WebSearchMode::Builtin) => WebSearchMode::Builtin,
        Some(v1::WebSearchMode::Tool) => WebSearchMode::Tool,
        None | Some(v1::WebSearchMode::Unspecified) => WebSearchMode::Unspecified,
    }
}
