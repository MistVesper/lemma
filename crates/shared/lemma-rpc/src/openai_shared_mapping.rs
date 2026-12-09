use lemma_model::{
    OpenaiBoolFeature, OpenaiFloatRangeFeature, OpenaiPromptCacheRetentionFeature,
    OpenaiReasoningEffortFeature, OpenaiTokenLimitFeature, OpenaiToolChoiceFeature,
    OpenaiVerbosityFeature, OpenaiWebSearchOptionsFeature,
};
use lemma_proto::lemma::v1;

use crate::openai_chat_enums::{
    context_size_from_proto, context_size_to_proto, effort_from_proto, effort_to_proto,
    retention_from_proto, retention_to_proto, tool_choice_from_proto, tool_choice_to_proto,
    verbosity_from_proto, verbosity_to_proto,
};

pub(crate) fn bool_feature_from_proto(b: &v1::OpenaiBoolFeatureView<'_>) -> OpenaiBoolFeature {
    OpenaiBoolFeature {
        default_value: b.default_value,
    }
}

pub(crate) fn bool_feature_to_proto(b: OpenaiBoolFeature) -> v1::OpenaiBoolFeature {
    v1::OpenaiBoolFeature {
        default_value: b.default_value,
        ..Default::default()
    }
}

pub(crate) fn token_limit_from_proto(
    l: &v1::OpenaiTokenLimitFeatureView<'_>,
) -> OpenaiTokenLimitFeature {
    OpenaiTokenLimitFeature {
        max: l.max,
        default_value: l.default_value,
    }
}

pub(crate) fn token_limit_to_proto(l: OpenaiTokenLimitFeature) -> v1::OpenaiTokenLimitFeature {
    v1::OpenaiTokenLimitFeature {
        max: l.max,
        default_value: l.default_value,
        ..Default::default()
    }
}

pub(crate) fn float_range_from_proto(
    r: &v1::OpenaiFloatRangeFeatureView<'_>,
) -> OpenaiFloatRangeFeature {
    OpenaiFloatRangeFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
    }
}

pub(crate) fn float_range_to_proto(r: OpenaiFloatRangeFeature) -> v1::OpenaiFloatRangeFeature {
    v1::OpenaiFloatRangeFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
        ..Default::default()
    }
}

pub(crate) fn effort_feature_from_proto(
    r: &v1::OpenaiReasoningEffortFeatureView<'_>,
) -> OpenaiReasoningEffortFeature {
    OpenaiReasoningEffortFeature {
        values: r
            .values
            .iter()
            .filter_map(|v| v.as_known().and_then(effort_from_proto))
            .collect(),
        default_value: r
            .default_value
            .and_then(|v| v.as_known())
            .and_then(effort_from_proto),
    }
}

pub(crate) fn effort_feature_to_proto(
    r: OpenaiReasoningEffortFeature,
) -> v1::OpenaiReasoningEffortFeature {
    v1::OpenaiReasoningEffortFeature {
        values: r
            .values
            .into_iter()
            .map(|v| effort_to_proto(v).into())
            .collect(),
        default_value: r.default_value.map(|v| effort_to_proto(v).into()),
        ..Default::default()
    }
}

pub(crate) fn web_search_feature_from_proto(
    w: &v1::OpenaiWebSearchOptionsFeatureView<'_>,
) -> OpenaiWebSearchOptionsFeature {
    OpenaiWebSearchOptionsFeature {
        context_sizes: w
            .context_sizes
            .iter()
            .filter_map(|v| v.as_known().and_then(context_size_from_proto))
            .collect(),
        default_context_size: w
            .default_context_size
            .and_then(|v| v.as_known())
            .and_then(context_size_from_proto),
    }
}

pub(crate) fn web_search_feature_to_proto(
    w: OpenaiWebSearchOptionsFeature,
) -> v1::OpenaiWebSearchOptionsFeature {
    v1::OpenaiWebSearchOptionsFeature {
        context_sizes: w
            .context_sizes
            .into_iter()
            .map(|v| context_size_to_proto(v).into())
            .collect(),
        default_context_size: w
            .default_context_size
            .map(|v| context_size_to_proto(v).into()),
        ..Default::default()
    }
}

pub(crate) fn verbosity_feature_from_proto(
    v: &v1::OpenaiVerbosityFeatureView<'_>,
) -> OpenaiVerbosityFeature {
    OpenaiVerbosityFeature {
        values: v
            .values
            .iter()
            .filter_map(|x| x.as_known().and_then(verbosity_from_proto))
            .collect(),
        default_value: v
            .default_value
            .and_then(|x| x.as_known())
            .and_then(verbosity_from_proto),
    }
}

pub(crate) fn verbosity_feature_to_proto(v: OpenaiVerbosityFeature) -> v1::OpenaiVerbosityFeature {
    v1::OpenaiVerbosityFeature {
        values: v
            .values
            .into_iter()
            .map(|x| verbosity_to_proto(x).into())
            .collect(),
        default_value: v.default_value.map(|x| verbosity_to_proto(x).into()),
        ..Default::default()
    }
}

pub(crate) fn retention_feature_from_proto(
    p: &v1::OpenaiPromptCacheRetentionFeatureView<'_>,
) -> OpenaiPromptCacheRetentionFeature {
    OpenaiPromptCacheRetentionFeature {
        values: p
            .values
            .iter()
            .filter_map(|v| v.as_known().and_then(retention_from_proto))
            .collect(),
        default_value: p
            .default_value
            .and_then(|v| v.as_known())
            .and_then(retention_from_proto),
    }
}

pub(crate) fn retention_feature_to_proto(
    p: OpenaiPromptCacheRetentionFeature,
) -> v1::OpenaiPromptCacheRetentionFeature {
    v1::OpenaiPromptCacheRetentionFeature {
        values: p
            .values
            .into_iter()
            .map(|v| retention_to_proto(v).into())
            .collect(),
        default_value: p.default_value.map(|v| retention_to_proto(v).into()),
        ..Default::default()
    }
}

pub(crate) fn tool_choice_feature_from_proto(
    c: &v1::OpenaiToolChoiceFeatureView<'_>,
) -> OpenaiToolChoiceFeature {
    OpenaiToolChoiceFeature {
        values: c
            .values
            .iter()
            .filter_map(|v| v.as_known().and_then(tool_choice_from_proto))
            .collect(),
        default_value: c
            .default_value
            .and_then(|v| v.as_known())
            .and_then(tool_choice_from_proto),
    }
}

pub(crate) fn tool_choice_feature_to_proto(
    c: OpenaiToolChoiceFeature,
) -> v1::OpenaiToolChoiceFeature {
    v1::OpenaiToolChoiceFeature {
        values: c
            .values
            .into_iter()
            .map(|v| tool_choice_to_proto(v).into())
            .collect(),
        default_value: c.default_value.map(|v| tool_choice_to_proto(v).into()),
        ..Default::default()
    }
}
