use lemma_model::{
    OpenaiReasoningContext, OpenaiReasoningMode, OpenaiReasoningSummary,
    OpenaiResponsesPromptCacheOptions, OpenaiResponsesPromptCacheTtl, OpenaiResponsesServiceTier,
};
use lemma_proto::lemma::v1;

use crate::openai_chat_enums::{cache_mode_from_proto, cache_mode_to_proto};

pub(crate) fn summary_from_proto(v: v1::OpenaiReasoningSummary) -> Option<OpenaiReasoningSummary> {
    match v {
        v1::OpenaiReasoningSummary::Auto => Some(OpenaiReasoningSummary::Auto),
        v1::OpenaiReasoningSummary::Concise => Some(OpenaiReasoningSummary::Concise),
        v1::OpenaiReasoningSummary::Detailed => Some(OpenaiReasoningSummary::Detailed),
        v1::OpenaiReasoningSummary::Unspecified => None,
    }
}

pub(crate) fn summary_to_proto(v: OpenaiReasoningSummary) -> v1::OpenaiReasoningSummary {
    match v {
        OpenaiReasoningSummary::Auto => v1::OpenaiReasoningSummary::Auto,
        OpenaiReasoningSummary::Concise => v1::OpenaiReasoningSummary::Concise,
        OpenaiReasoningSummary::Detailed => v1::OpenaiReasoningSummary::Detailed,
    }
}

pub(crate) fn reasoning_context_from_proto(
    v: v1::OpenaiReasoningContext,
) -> Option<OpenaiReasoningContext> {
    match v {
        v1::OpenaiReasoningContext::Auto => Some(OpenaiReasoningContext::Auto),
        v1::OpenaiReasoningContext::CurrentTurn => Some(OpenaiReasoningContext::CurrentTurn),
        v1::OpenaiReasoningContext::AllTurns => Some(OpenaiReasoningContext::AllTurns),
        v1::OpenaiReasoningContext::Unspecified => None,
    }
}

pub(crate) fn reasoning_context_to_proto(v: OpenaiReasoningContext) -> v1::OpenaiReasoningContext {
    match v {
        OpenaiReasoningContext::Auto => v1::OpenaiReasoningContext::Auto,
        OpenaiReasoningContext::CurrentTurn => v1::OpenaiReasoningContext::CurrentTurn,
        OpenaiReasoningContext::AllTurns => v1::OpenaiReasoningContext::AllTurns,
    }
}

pub(crate) fn reasoning_mode_from_proto(v: v1::OpenaiReasoningMode) -> Option<OpenaiReasoningMode> {
    match v {
        v1::OpenaiReasoningMode::Standard => Some(OpenaiReasoningMode::Standard),
        v1::OpenaiReasoningMode::Pro => Some(OpenaiReasoningMode::Pro),
        v1::OpenaiReasoningMode::Unspecified => None,
    }
}

pub(crate) fn reasoning_mode_to_proto(v: OpenaiReasoningMode) -> v1::OpenaiReasoningMode {
    match v {
        OpenaiReasoningMode::Standard => v1::OpenaiReasoningMode::Standard,
        OpenaiReasoningMode::Pro => v1::OpenaiReasoningMode::Pro,
    }
}

pub(crate) fn responses_tier_from_proto(
    v: v1::OpenaiResponsesServiceTier,
) -> Option<OpenaiResponsesServiceTier> {
    match v {
        v1::OpenaiResponsesServiceTier::Auto => Some(OpenaiResponsesServiceTier::Auto),
        v1::OpenaiResponsesServiceTier::Default => Some(OpenaiResponsesServiceTier::Default),
        v1::OpenaiResponsesServiceTier::Flex => Some(OpenaiResponsesServiceTier::Flex),
        v1::OpenaiResponsesServiceTier::Scale => Some(OpenaiResponsesServiceTier::Scale),
        v1::OpenaiResponsesServiceTier::Priority => Some(OpenaiResponsesServiceTier::Priority),
        v1::OpenaiResponsesServiceTier::Fast => Some(OpenaiResponsesServiceTier::Fast),
        v1::OpenaiResponsesServiceTier::Ultrafast => Some(OpenaiResponsesServiceTier::Ultrafast),
        v1::OpenaiResponsesServiceTier::Unspecified => None,
    }
}

pub(crate) fn responses_tier_to_proto(
    v: OpenaiResponsesServiceTier,
) -> v1::OpenaiResponsesServiceTier {
    match v {
        OpenaiResponsesServiceTier::Auto => v1::OpenaiResponsesServiceTier::Auto,
        OpenaiResponsesServiceTier::Default => v1::OpenaiResponsesServiceTier::Default,
        OpenaiResponsesServiceTier::Flex => v1::OpenaiResponsesServiceTier::Flex,
        OpenaiResponsesServiceTier::Scale => v1::OpenaiResponsesServiceTier::Scale,
        OpenaiResponsesServiceTier::Priority => v1::OpenaiResponsesServiceTier::Priority,
        OpenaiResponsesServiceTier::Fast => v1::OpenaiResponsesServiceTier::Fast,
        OpenaiResponsesServiceTier::Ultrafast => v1::OpenaiResponsesServiceTier::Ultrafast,
    }
}

pub(crate) fn responses_cache_ttl_from_proto(
    v: v1::OpenaiResponsesPromptCacheTtl,
) -> Option<OpenaiResponsesPromptCacheTtl> {
    match v {
        v1::OpenaiResponsesPromptCacheTtl::OPENAI_RESPONSES_PROMPT_CACHE_TTL_30M => {
            Some(OpenaiResponsesPromptCacheTtl::M30)
        }
        v1::OpenaiResponsesPromptCacheTtl::OPENAI_RESPONSES_PROMPT_CACHE_TTL_12H => {
            Some(OpenaiResponsesPromptCacheTtl::H12)
        }
        v1::OpenaiResponsesPromptCacheTtl::OPENAI_RESPONSES_PROMPT_CACHE_TTL_UNSPECIFIED => None,
    }
}

pub(crate) fn responses_cache_ttl_to_proto(
    v: OpenaiResponsesPromptCacheTtl,
) -> v1::OpenaiResponsesPromptCacheTtl {
    match v {
        OpenaiResponsesPromptCacheTtl::M30 => {
            v1::OpenaiResponsesPromptCacheTtl::OPENAI_RESPONSES_PROMPT_CACHE_TTL_30M
        }
        OpenaiResponsesPromptCacheTtl::H12 => {
            v1::OpenaiResponsesPromptCacheTtl::OPENAI_RESPONSES_PROMPT_CACHE_TTL_12H
        }
    }
}

pub(crate) fn responses_cache_options_from_proto(
    p: &v1::OpenaiResponsesPromptCacheOptionsView<'_>,
) -> OpenaiResponsesPromptCacheOptions {
    OpenaiResponsesPromptCacheOptions {
        mode: p
            .mode
            .and_then(|v| v.as_known())
            .and_then(cache_mode_from_proto),
        ttl: p
            .ttl
            .and_then(|v| v.as_known())
            .and_then(responses_cache_ttl_from_proto),
    }
}

pub(crate) fn responses_cache_options_to_proto(
    p: OpenaiResponsesPromptCacheOptions,
) -> v1::OpenaiResponsesPromptCacheOptions {
    v1::OpenaiResponsesPromptCacheOptions {
        mode: p.mode.map(|v| cache_mode_to_proto(v).into()),
        ttl: p.ttl.map(|v| responses_cache_ttl_to_proto(v).into()),
        ..Default::default()
    }
}
