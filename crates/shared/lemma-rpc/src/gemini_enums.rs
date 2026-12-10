use lemma_model::{
    GeminiBoolFeature, GeminiFloatRangeFeature, GeminiFunctionCallingMode, GeminiIntRangeFeature,
    GeminiMediaResolution, GeminiSeedFeature, GeminiServiceTier, GeminiThinkingBudgetFeature,
    GeminiThinkingLevel, GeminiTokenLimitFeature,
};
use lemma_proto::lemma::v1;

pub(crate) fn gemini_thinking_level_from_proto(
    v: v1::GeminiThinkingLevel,
) -> Option<GeminiThinkingLevel> {
    match v {
        v1::GeminiThinkingLevel::Minimal => Some(GeminiThinkingLevel::Minimal),
        v1::GeminiThinkingLevel::Low => Some(GeminiThinkingLevel::Low),
        v1::GeminiThinkingLevel::Medium => Some(GeminiThinkingLevel::Medium),
        v1::GeminiThinkingLevel::High => Some(GeminiThinkingLevel::High),
        v1::GeminiThinkingLevel::Xhigh => Some(GeminiThinkingLevel::Xhigh),
        v1::GeminiThinkingLevel::Unspecified => None,
    }
}

pub(crate) fn gemini_thinking_level_to_proto(v: GeminiThinkingLevel) -> v1::GeminiThinkingLevel {
    match v {
        GeminiThinkingLevel::Minimal => v1::GeminiThinkingLevel::Minimal,
        GeminiThinkingLevel::Low => v1::GeminiThinkingLevel::Low,
        GeminiThinkingLevel::Medium => v1::GeminiThinkingLevel::Medium,
        GeminiThinkingLevel::High => v1::GeminiThinkingLevel::High,
        GeminiThinkingLevel::Xhigh => v1::GeminiThinkingLevel::Xhigh,
    }
}

pub(crate) fn gemini_tier_from_proto(v: v1::GeminiServiceTier) -> Option<GeminiServiceTier> {
    match v {
        v1::GeminiServiceTier::Standard => Some(GeminiServiceTier::Standard),
        v1::GeminiServiceTier::Flex => Some(GeminiServiceTier::Flex),
        v1::GeminiServiceTier::Priority => Some(GeminiServiceTier::Priority),
        v1::GeminiServiceTier::Unspecified => None,
    }
}

pub(crate) fn gemini_tier_to_proto(v: GeminiServiceTier) -> v1::GeminiServiceTier {
    match v {
        GeminiServiceTier::Standard => v1::GeminiServiceTier::Standard,
        GeminiServiceTier::Flex => v1::GeminiServiceTier::Flex,
        GeminiServiceTier::Priority => v1::GeminiServiceTier::Priority,
    }
}

pub(crate) fn gemini_fc_mode_from_proto(
    v: v1::GeminiFunctionCallingMode,
) -> Option<GeminiFunctionCallingMode> {
    match v {
        v1::GeminiFunctionCallingMode::Auto => Some(GeminiFunctionCallingMode::Auto),
        v1::GeminiFunctionCallingMode::None => Some(GeminiFunctionCallingMode::None),
        v1::GeminiFunctionCallingMode::Any => Some(GeminiFunctionCallingMode::Any),
        v1::GeminiFunctionCallingMode::Validated => Some(GeminiFunctionCallingMode::Validated),
        v1::GeminiFunctionCallingMode::AnyFirstStep => {
            Some(GeminiFunctionCallingMode::AnyFirstStep)
        }
        v1::GeminiFunctionCallingMode::Unspecified => None,
    }
}

pub(crate) fn gemini_fc_mode_to_proto(
    v: GeminiFunctionCallingMode,
) -> v1::GeminiFunctionCallingMode {
    match v {
        GeminiFunctionCallingMode::Auto => v1::GeminiFunctionCallingMode::Auto,
        GeminiFunctionCallingMode::None => v1::GeminiFunctionCallingMode::None,
        GeminiFunctionCallingMode::Any => v1::GeminiFunctionCallingMode::Any,
        GeminiFunctionCallingMode::Validated => v1::GeminiFunctionCallingMode::Validated,
        GeminiFunctionCallingMode::AnyFirstStep => v1::GeminiFunctionCallingMode::AnyFirstStep,
    }
}

pub(crate) fn gemini_media_res_from_proto(
    v: v1::GeminiMediaResolution,
) -> Option<GeminiMediaResolution> {
    match v {
        v1::GeminiMediaResolution::Low => Some(GeminiMediaResolution::Low),
        v1::GeminiMediaResolution::Medium => Some(GeminiMediaResolution::Medium),
        v1::GeminiMediaResolution::High => Some(GeminiMediaResolution::High),
        v1::GeminiMediaResolution::Unspecified => None,
    }
}

pub(crate) fn gemini_media_res_to_proto(v: GeminiMediaResolution) -> v1::GeminiMediaResolution {
    match v {
        GeminiMediaResolution::Low => v1::GeminiMediaResolution::Low,
        GeminiMediaResolution::Medium => v1::GeminiMediaResolution::Medium,
        GeminiMediaResolution::High => v1::GeminiMediaResolution::High,
    }
}

pub(crate) fn bool_from_proto(b: &v1::GeminiBoolFeatureView<'_>) -> GeminiBoolFeature {
    GeminiBoolFeature {
        default_value: b.default_value,
    }
}

pub(crate) fn bool_to_proto(b: GeminiBoolFeature) -> v1::GeminiBoolFeature {
    v1::GeminiBoolFeature {
        default_value: b.default_value,
        ..Default::default()
    }
}

pub(crate) fn limit_from_proto(l: &v1::GeminiTokenLimitFeatureView<'_>) -> GeminiTokenLimitFeature {
    GeminiTokenLimitFeature {
        max: l.max,
        default_value: l.default_value,
    }
}

pub(crate) fn limit_to_proto(l: GeminiTokenLimitFeature) -> v1::GeminiTokenLimitFeature {
    v1::GeminiTokenLimitFeature {
        max: l.max,
        default_value: l.default_value,
        ..Default::default()
    }
}

pub(crate) fn int_from_proto(r: &v1::GeminiIntRangeFeatureView<'_>) -> GeminiIntRangeFeature {
    GeminiIntRangeFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
    }
}

pub(crate) fn int_to_proto(r: GeminiIntRangeFeature) -> v1::GeminiIntRangeFeature {
    v1::GeminiIntRangeFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
        ..Default::default()
    }
}

pub(crate) fn budget_from_proto(
    r: &v1::GeminiThinkingBudgetFeatureView<'_>,
) -> GeminiThinkingBudgetFeature {
    GeminiThinkingBudgetFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
    }
}

pub(crate) fn budget_to_proto(r: GeminiThinkingBudgetFeature) -> v1::GeminiThinkingBudgetFeature {
    v1::GeminiThinkingBudgetFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
        ..Default::default()
    }
}

pub(crate) fn float_from_proto(r: &v1::GeminiFloatRangeFeatureView<'_>) -> GeminiFloatRangeFeature {
    GeminiFloatRangeFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
    }
}

pub(crate) fn float_to_proto(r: GeminiFloatRangeFeature) -> v1::GeminiFloatRangeFeature {
    v1::GeminiFloatRangeFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
        ..Default::default()
    }
}

pub(crate) fn seed_from_proto(s: &v1::GeminiSeedFeatureView<'_>) -> GeminiSeedFeature {
    GeminiSeedFeature {
        default_value: s.default_value,
    }
}

pub(crate) fn seed_to_proto(s: GeminiSeedFeature) -> v1::GeminiSeedFeature {
    v1::GeminiSeedFeature {
        default_value: s.default_value,
        ..Default::default()
    }
}
