use lemma_model::{
    AnthropicBoolFeature, AnthropicCacheControl, AnthropicCacheTtl, AnthropicEffort,
    AnthropicFloatRangeFeature, AnthropicIntRangeFeature, AnthropicServiceTier, AnthropicSpeed,
    AnthropicThinkingDisplay, AnthropicThinkingType, AnthropicTokenLimitFeature,
    AnthropicToolChoice, AnthropicWebSearchOptions,
};
use lemma_proto::lemma::v1;

pub(crate) fn anthropic_effort_from_proto(v: v1::AnthropicEffort) -> Option<AnthropicEffort> {
    match v {
        v1::AnthropicEffort::Low => Some(AnthropicEffort::Low),
        v1::AnthropicEffort::Medium => Some(AnthropicEffort::Medium),
        v1::AnthropicEffort::High => Some(AnthropicEffort::High),
        v1::AnthropicEffort::Xhigh => Some(AnthropicEffort::Xhigh),
        v1::AnthropicEffort::Max => Some(AnthropicEffort::Max),
        v1::AnthropicEffort::Unspecified => None,
    }
}

pub(crate) fn anthropic_effort_to_proto(v: AnthropicEffort) -> v1::AnthropicEffort {
    match v {
        AnthropicEffort::Low => v1::AnthropicEffort::Low,
        AnthropicEffort::Medium => v1::AnthropicEffort::Medium,
        AnthropicEffort::High => v1::AnthropicEffort::High,
        AnthropicEffort::Xhigh => v1::AnthropicEffort::Xhigh,
        AnthropicEffort::Max => v1::AnthropicEffort::Max,
    }
}

pub(crate) fn anthropic_thinking_from_proto(
    v: v1::AnthropicThinkingType,
) -> Option<AnthropicThinkingType> {
    match v {
        v1::AnthropicThinkingType::Adaptive => Some(AnthropicThinkingType::Adaptive),
        v1::AnthropicThinkingType::Enabled => Some(AnthropicThinkingType::Enabled),
        v1::AnthropicThinkingType::Disabled => Some(AnthropicThinkingType::Disabled),
        v1::AnthropicThinkingType::BetweenTools => Some(AnthropicThinkingType::BetweenTools),
        v1::AnthropicThinkingType::Unspecified => None,
    }
}

pub(crate) fn anthropic_thinking_to_proto(v: AnthropicThinkingType) -> v1::AnthropicThinkingType {
    match v {
        AnthropicThinkingType::Adaptive => v1::AnthropicThinkingType::Adaptive,
        AnthropicThinkingType::Enabled => v1::AnthropicThinkingType::Enabled,
        AnthropicThinkingType::Disabled => v1::AnthropicThinkingType::Disabled,
        AnthropicThinkingType::BetweenTools => v1::AnthropicThinkingType::BetweenTools,
    }
}

pub(crate) fn anthropic_display_from_proto(
    v: v1::AnthropicThinkingDisplay,
) -> Option<AnthropicThinkingDisplay> {
    match v {
        v1::AnthropicThinkingDisplay::Summarized => Some(AnthropicThinkingDisplay::Summarized),
        v1::AnthropicThinkingDisplay::Omitted => Some(AnthropicThinkingDisplay::Omitted),
        v1::AnthropicThinkingDisplay::Unspecified => None,
    }
}

pub(crate) fn anthropic_display_to_proto(
    v: AnthropicThinkingDisplay,
) -> v1::AnthropicThinkingDisplay {
    match v {
        AnthropicThinkingDisplay::Summarized => v1::AnthropicThinkingDisplay::Summarized,
        AnthropicThinkingDisplay::Omitted => v1::AnthropicThinkingDisplay::Omitted,
    }
}

pub(crate) fn anthropic_cache_ttl_from_proto(
    v: v1::AnthropicCacheTtl,
) -> Option<AnthropicCacheTtl> {
    match v {
        v1::AnthropicCacheTtl::ANTHROPIC_CACHE_TTL_5M => Some(AnthropicCacheTtl::M5),
        v1::AnthropicCacheTtl::ANTHROPIC_CACHE_TTL_1H => Some(AnthropicCacheTtl::H1),
        v1::AnthropicCacheTtl::ANTHROPIC_CACHE_TTL_UNSPECIFIED => None,
    }
}

pub(crate) fn anthropic_cache_ttl_to_proto(v: AnthropicCacheTtl) -> v1::AnthropicCacheTtl {
    match v {
        AnthropicCacheTtl::M5 => v1::AnthropicCacheTtl::ANTHROPIC_CACHE_TTL_5M,
        AnthropicCacheTtl::H1 => v1::AnthropicCacheTtl::ANTHROPIC_CACHE_TTL_1H,
    }
}

pub(crate) fn anthropic_cache_control_from_proto(
    c: &v1::AnthropicCacheControlView<'_>,
) -> AnthropicCacheControl {
    AnthropicCacheControl {
        ttl: c
            .ttl
            .and_then(|v| v.as_known())
            .and_then(anthropic_cache_ttl_from_proto),
    }
}

pub(crate) fn anthropic_cache_control_to_proto(
    c: AnthropicCacheControl,
) -> v1::AnthropicCacheControl {
    v1::AnthropicCacheControl {
        ttl: c.ttl.map(|v| anthropic_cache_ttl_to_proto(v).into()),
        ..Default::default()
    }
}

pub(crate) fn anthropic_tier_from_proto(
    v: v1::AnthropicServiceTier,
) -> Option<AnthropicServiceTier> {
    match v {
        v1::AnthropicServiceTier::Auto => Some(AnthropicServiceTier::Auto),
        v1::AnthropicServiceTier::StandardOnly => Some(AnthropicServiceTier::StandardOnly),
        v1::AnthropicServiceTier::Unspecified => None,
    }
}

pub(crate) fn anthropic_tier_to_proto(v: AnthropicServiceTier) -> v1::AnthropicServiceTier {
    match v {
        AnthropicServiceTier::Auto => v1::AnthropicServiceTier::Auto,
        AnthropicServiceTier::StandardOnly => v1::AnthropicServiceTier::StandardOnly,
    }
}

pub(crate) fn anthropic_speed_from_proto(v: v1::AnthropicSpeed) -> Option<AnthropicSpeed> {
    match v {
        v1::AnthropicSpeed::Standard => Some(AnthropicSpeed::Standard),
        v1::AnthropicSpeed::Fast => Some(AnthropicSpeed::Fast),
        v1::AnthropicSpeed::Unspecified => None,
    }
}

pub(crate) fn anthropic_speed_to_proto(v: AnthropicSpeed) -> v1::AnthropicSpeed {
    match v {
        AnthropicSpeed::Standard => v1::AnthropicSpeed::Standard,
        AnthropicSpeed::Fast => v1::AnthropicSpeed::Fast,
    }
}

pub(crate) fn anthropic_tool_choice_from_proto(
    v: v1::AnthropicToolChoice,
) -> Option<AnthropicToolChoice> {
    match v {
        v1::AnthropicToolChoice::Auto => Some(AnthropicToolChoice::Auto),
        v1::AnthropicToolChoice::None => Some(AnthropicToolChoice::None),
        v1::AnthropicToolChoice::Any => Some(AnthropicToolChoice::Any),
        v1::AnthropicToolChoice::AnyFirstStep => Some(AnthropicToolChoice::AnyFirstStep),
        v1::AnthropicToolChoice::Unspecified => None,
    }
}

pub(crate) fn anthropic_tool_choice_to_proto(v: AnthropicToolChoice) -> v1::AnthropicToolChoice {
    match v {
        AnthropicToolChoice::Auto => v1::AnthropicToolChoice::Auto,
        AnthropicToolChoice::None => v1::AnthropicToolChoice::None,
        AnthropicToolChoice::Any => v1::AnthropicToolChoice::Any,
        AnthropicToolChoice::AnyFirstStep => v1::AnthropicToolChoice::AnyFirstStep,
    }
}

pub(crate) fn anthropic_web_search_options_from_proto(
    w: &v1::AnthropicWebSearchOptionsView<'_>,
) -> AnthropicWebSearchOptions {
    AnthropicWebSearchOptions {
        max_uses: w.max_uses,
    }
}

pub(crate) fn bool_from_proto(b: &v1::AnthropicBoolFeatureView<'_>) -> AnthropicBoolFeature {
    AnthropicBoolFeature {
        default_value: b.default_value,
    }
}

pub(crate) fn bool_to_proto(b: AnthropicBoolFeature) -> v1::AnthropicBoolFeature {
    v1::AnthropicBoolFeature {
        default_value: b.default_value,
        ..Default::default()
    }
}

pub(crate) fn limit_from_proto(
    l: &v1::AnthropicTokenLimitFeatureView<'_>,
) -> AnthropicTokenLimitFeature {
    AnthropicTokenLimitFeature {
        max: l.max,
        default_value: l.default_value,
    }
}

pub(crate) fn limit_to_proto(l: AnthropicTokenLimitFeature) -> v1::AnthropicTokenLimitFeature {
    v1::AnthropicTokenLimitFeature {
        max: l.max,
        default_value: l.default_value,
        ..Default::default()
    }
}

pub(crate) fn int_from_proto(r: &v1::AnthropicIntRangeFeatureView<'_>) -> AnthropicIntRangeFeature {
    AnthropicIntRangeFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
    }
}

pub(crate) fn int_to_proto(r: AnthropicIntRangeFeature) -> v1::AnthropicIntRangeFeature {
    v1::AnthropicIntRangeFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
        ..Default::default()
    }
}

pub(crate) fn float_from_proto(
    r: &v1::AnthropicFloatRangeFeatureView<'_>,
) -> AnthropicFloatRangeFeature {
    AnthropicFloatRangeFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
    }
}

pub(crate) fn float_to_proto(r: AnthropicFloatRangeFeature) -> v1::AnthropicFloatRangeFeature {
    v1::AnthropicFloatRangeFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
        ..Default::default()
    }
}
