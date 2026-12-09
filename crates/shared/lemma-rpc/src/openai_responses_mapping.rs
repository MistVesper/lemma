use buffa::MessageField;

use lemma_model::{
    OpenaiReasoningContextFeature, OpenaiReasoningModeFeature, OpenaiReasoningSummaryFeature,
    OpenaiResponsesFeatures, OpenaiResponsesPromptCacheOptionsFeature,
    OpenaiResponsesServiceTierFeature,
};
use lemma_proto::lemma::v1;

use crate::openai_responses_enums::{
    reasoning_context_from_proto, reasoning_context_to_proto, reasoning_mode_from_proto,
    reasoning_mode_to_proto, responses_cache_options_from_proto, responses_cache_options_to_proto,
    responses_cache_ttl_from_proto, responses_cache_ttl_to_proto, responses_tier_from_proto,
    responses_tier_to_proto, summary_from_proto, summary_to_proto,
};
use crate::openai_shared_mapping::{
    bool_feature_from_proto, bool_feature_to_proto, effort_feature_from_proto,
    effort_feature_to_proto, float_range_from_proto, float_range_to_proto,
    retention_feature_from_proto, retention_feature_to_proto, token_limit_from_proto,
    token_limit_to_proto, tool_choice_feature_from_proto, tool_choice_feature_to_proto,
    verbosity_feature_from_proto, verbosity_feature_to_proto, web_search_feature_from_proto,
    web_search_feature_to_proto,
};

pub(crate) fn responses_features_from_proto(
    f: &v1::OpenaiResponsesFeaturesView<'_>,
) -> OpenaiResponsesFeatures {
    OpenaiResponsesFeatures {
        tools: f.tools,
        encrypted_reasoning: f.encrypted_reasoning,
        prompt_cache_key: f.prompt_cache_key,
        image_input: f.image_input,
        file_input: f.file_input,
        stream: f.stream.as_option().map(bool_feature_from_proto),
        store: f.store.as_option().map(bool_feature_from_proto),
        reasoning_effort: f
            .reasoning_effort
            .as_option()
            .map(effort_feature_from_proto),
        reasoning_summary: f
            .reasoning_summary
            .as_option()
            .map(|s| OpenaiReasoningSummaryFeature {
                values: s
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(summary_from_proto))
                    .collect(),
                default_value: s
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(summary_from_proto),
            }),
        reasoning_context: f
            .reasoning_context
            .as_option()
            .map(|c| OpenaiReasoningContextFeature {
                values: c
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(reasoning_context_from_proto))
                    .collect(),
                default_value: c
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(reasoning_context_from_proto),
            }),
        reasoning_mode: f
            .reasoning_mode
            .as_option()
            .map(|m| OpenaiReasoningModeFeature {
                values: m
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(reasoning_mode_from_proto))
                    .collect(),
                default_value: m
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(reasoning_mode_from_proto),
            }),
        service_tier: f
            .service_tier
            .as_option()
            .map(|s| OpenaiResponsesServiceTierFeature {
                values: s
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(responses_tier_from_proto))
                    .collect(),
                default_value: s
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(responses_tier_from_proto),
            }),
        web_search: f.web_search.as_option().map(web_search_feature_from_proto),
        tool_choice: f
            .tool_choice
            .as_option()
            .map(tool_choice_feature_from_proto),
        max_output_tokens: f.max_output_tokens.as_option().map(token_limit_from_proto),
        max_tool_calls: f.max_tool_calls.as_option().map(token_limit_from_proto),
        text_verbosity: f
            .text_verbosity
            .as_option()
            .map(verbosity_feature_from_proto),
        prompt_cache_options: f.prompt_cache_options.as_option().map(|p| {
            OpenaiResponsesPromptCacheOptionsFeature {
                ttls: p
                    .ttls
                    .iter()
                    .filter_map(|t| t.as_known().and_then(responses_cache_ttl_from_proto))
                    .collect(),
                default_value: p
                    .default_value
                    .as_option()
                    .map(responses_cache_options_from_proto),
            }
        }),
        prompt_cache_retention: f
            .prompt_cache_retention
            .as_option()
            .map(retention_feature_from_proto),
        temperature: f.temperature.as_option().map(float_range_from_proto),
        top_p: f.top_p.as_option().map(float_range_from_proto),
        parallel_tool_calls: f
            .parallel_tool_calls
            .as_option()
            .map(bool_feature_from_proto),
    }
}

pub(crate) fn responses_features_to_proto(
    f: OpenaiResponsesFeatures,
) -> v1::OpenaiResponsesFeatures {
    v1::OpenaiResponsesFeatures {
        tools: f.tools,
        encrypted_reasoning: f.encrypted_reasoning,
        prompt_cache_key: f.prompt_cache_key,
        image_input: f.image_input,
        file_input: f.file_input,
        stream: MessageField::from(f.stream.map(bool_feature_to_proto)),
        store: MessageField::from(f.store.map(bool_feature_to_proto)),
        reasoning_effort: MessageField::from(f.reasoning_effort.map(effort_feature_to_proto)),
        reasoning_summary: MessageField::from(f.reasoning_summary.map(|s| {
            v1::OpenaiReasoningSummaryFeature {
                values: s
                    .values
                    .into_iter()
                    .map(|v| summary_to_proto(v).into())
                    .collect(),
                default_value: s.default_value.map(|v| summary_to_proto(v).into()),
                ..Default::default()
            }
        })),
        reasoning_context: MessageField::from(f.reasoning_context.map(|c| {
            v1::OpenaiReasoningContextFeature {
                values: c
                    .values
                    .into_iter()
                    .map(|v| reasoning_context_to_proto(v).into())
                    .collect(),
                default_value: c
                    .default_value
                    .map(|v| reasoning_context_to_proto(v).into()),
                ..Default::default()
            }
        })),
        reasoning_mode: MessageField::from(f.reasoning_mode.map(|m| {
            v1::OpenaiReasoningModeFeature {
                values: m
                    .values
                    .into_iter()
                    .map(|v| reasoning_mode_to_proto(v).into())
                    .collect(),
                default_value: m.default_value.map(|v| reasoning_mode_to_proto(v).into()),
                ..Default::default()
            }
        })),
        service_tier: MessageField::from(f.service_tier.map(|s| {
            v1::OpenaiResponsesServiceTierFeature {
                values: s
                    .values
                    .into_iter()
                    .map(|v| responses_tier_to_proto(v).into())
                    .collect(),
                default_value: s.default_value.map(|v| responses_tier_to_proto(v).into()),
                ..Default::default()
            }
        })),
        web_search: MessageField::from(f.web_search.map(web_search_feature_to_proto)),
        tool_choice: MessageField::from(f.tool_choice.map(tool_choice_feature_to_proto)),
        max_output_tokens: MessageField::from(f.max_output_tokens.map(token_limit_to_proto)),
        max_tool_calls: MessageField::from(f.max_tool_calls.map(token_limit_to_proto)),
        text_verbosity: MessageField::from(f.text_verbosity.map(verbosity_feature_to_proto)),
        prompt_cache_options: MessageField::from(f.prompt_cache_options.map(|p| {
            v1::OpenaiResponsesPromptCacheOptionsFeature {
                ttls: p
                    .ttls
                    .into_iter()
                    .map(|t| responses_cache_ttl_to_proto(t).into())
                    .collect(),
                default_value: MessageField::from(
                    p.default_value.map(responses_cache_options_to_proto),
                ),
                ..Default::default()
            }
        })),
        prompt_cache_retention: MessageField::from(
            f.prompt_cache_retention.map(retention_feature_to_proto),
        ),
        temperature: MessageField::from(f.temperature.map(float_range_to_proto)),
        top_p: MessageField::from(f.top_p.map(float_range_to_proto)),
        parallel_tool_calls: MessageField::from(f.parallel_tool_calls.map(bool_feature_to_proto)),
        ..Default::default()
    }
}
