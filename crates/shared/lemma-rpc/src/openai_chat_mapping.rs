use buffa::MessageField;

use lemma_model::{
    OpenaiChatFeatures, OpenaiIntRangeFeature, OpenaiPromptCacheOptionsFeature,
    OpenaiServiceTierFeature, OpenaiStopFeature, OpenaiThinkingFeature,
};
use lemma_proto::lemma::v1;

use crate::openai_chat_enums::{
    cache_ttl_from_proto, cache_ttl_to_proto, thinking_from_proto, thinking_to_proto,
    tier_from_proto, tier_to_proto,
};
use crate::openai_shared_mapping::{
    bool_feature_from_proto, bool_feature_to_proto, effort_feature_from_proto,
    effort_feature_to_proto, float_range_from_proto, float_range_to_proto,
    retention_feature_from_proto, retention_feature_to_proto, token_limit_from_proto,
    token_limit_to_proto, tool_choice_feature_from_proto, tool_choice_feature_to_proto,
    verbosity_feature_from_proto, verbosity_feature_to_proto, web_search_feature_from_proto,
    web_search_feature_to_proto,
};
use crate::request_options_mapping::{cache_options_from_proto, cache_options_to_proto};

pub(crate) fn features_from_proto(f: &v1::OpenaiChatFeaturesView<'_>) -> OpenaiChatFeatures {
    OpenaiChatFeatures {
        tools: f.tools,
        developer_role: f.developer_role,
        stream_include_usage: f.stream_include_usage,
        prompt_cache_key: f.prompt_cache_key,
        image_input: f.image_input,
        audio_input: f.audio_input,
        file_input: f.file_input,
        video_input: f.video_input,
        reasoning_effort: f
            .reasoning_effort
            .as_option()
            .map(effort_feature_from_proto),
        thinking: f.thinking.as_option().map(|t| OpenaiThinkingFeature {
            types: t
                .types
                .iter()
                .filter_map(|v| v.as_known().and_then(thinking_from_proto))
                .collect(),
            default_type: t
                .default_type
                .and_then(|v| v.as_known())
                .and_then(thinking_from_proto),
        }),
        enable_thinking: f.enable_thinking.as_option().map(bool_feature_from_proto),
        service_tier: f
            .service_tier
            .as_option()
            .map(|s| OpenaiServiceTierFeature {
                values: s
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(tier_from_proto))
                    .collect(),
                default_value: s
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(tier_from_proto),
            }),
        web_search_options: f
            .web_search_options
            .as_option()
            .map(web_search_feature_from_proto),
        deepseek_web_search: f.deepseek_web_search,
        glm_web_search: f.glm_web_search,
        max_completion_tokens: f
            .max_completion_tokens
            .as_option()
            .map(token_limit_from_proto),
        max_tokens: f.max_tokens.as_option().map(token_limit_from_proto),
        verbosity: f.verbosity.as_option().map(verbosity_feature_from_proto),
        prompt_cache_options: f.prompt_cache_options.as_option().map(|p| {
            OpenaiPromptCacheOptionsFeature {
                ttls: p
                    .ttls
                    .iter()
                    .filter_map(|t| t.as_known().and_then(cache_ttl_from_proto))
                    .collect(),
                default_value: p.default_value.as_option().map(cache_options_from_proto),
            }
        }),
        prompt_cache_retention: f
            .prompt_cache_retention
            .as_option()
            .map(retention_feature_from_proto),
        temperature: f.temperature.as_option().map(float_range_from_proto),
        top_p: f.top_p.as_option().map(float_range_from_proto),
        top_k: f.top_k.as_option().map(|r| OpenaiIntRangeFeature {
            min: r.min,
            max: r.max,
            default_value: r.default_value,
        }),
        frequency_penalty: f.frequency_penalty.as_option().map(float_range_from_proto),
        presence_penalty: f.presence_penalty.as_option().map(float_range_from_proto),
        parallel_tool_calls: f
            .parallel_tool_calls
            .as_option()
            .map(bool_feature_from_proto),
        stop: f.stop.as_option().map(|s| OpenaiStopFeature {
            max_sequences: s.max_sequences,
        }),
        stream: f.stream.as_option().map(bool_feature_from_proto),
        store: f.store.as_option().map(bool_feature_from_proto),
        tool_choice: f
            .tool_choice
            .as_option()
            .map(tool_choice_feature_from_proto),
    }
}

pub(crate) fn features_to_proto(f: OpenaiChatFeatures) -> v1::OpenaiChatFeatures {
    v1::OpenaiChatFeatures {
        tools: f.tools,
        developer_role: f.developer_role,
        stream_include_usage: f.stream_include_usage,
        prompt_cache_key: f.prompt_cache_key,
        image_input: f.image_input,
        audio_input: f.audio_input,
        file_input: f.file_input,
        video_input: f.video_input,
        reasoning_effort: MessageField::from(f.reasoning_effort.map(effort_feature_to_proto)),
        thinking: MessageField::from(f.thinking.map(|t| {
            v1::OpenaiThinkingFeature {
                types: t
                    .types
                    .into_iter()
                    .map(|v| thinking_to_proto(v).into())
                    .collect(),
                default_type: t.default_type.map(|v| thinking_to_proto(v).into()),
                ..Default::default()
            }
        })),
        enable_thinking: MessageField::from(f.enable_thinking.map(bool_feature_to_proto)),
        service_tier: MessageField::from(f.service_tier.map(|s| {
            v1::OpenaiServiceTierFeature {
                values: s
                    .values
                    .into_iter()
                    .map(|v| tier_to_proto(v).into())
                    .collect(),
                default_value: s.default_value.map(|v| tier_to_proto(v).into()),
                ..Default::default()
            }
        })),
        web_search_options: MessageField::from(
            f.web_search_options.map(web_search_feature_to_proto),
        ),
        deepseek_web_search: f.deepseek_web_search,
        glm_web_search: f.glm_web_search,
        max_completion_tokens: MessageField::from(
            f.max_completion_tokens.map(token_limit_to_proto),
        ),
        max_tokens: MessageField::from(f.max_tokens.map(token_limit_to_proto)),
        verbosity: MessageField::from(f.verbosity.map(verbosity_feature_to_proto)),
        prompt_cache_options: MessageField::from(f.prompt_cache_options.map(|p| {
            v1::OpenaiPromptCacheOptionsFeature {
                ttls: p
                    .ttls
                    .into_iter()
                    .map(|t| cache_ttl_to_proto(t).into())
                    .collect(),
                default_value: MessageField::from(p.default_value.map(cache_options_to_proto)),
                ..Default::default()
            }
        })),
        prompt_cache_retention: MessageField::from(
            f.prompt_cache_retention.map(retention_feature_to_proto),
        ),
        temperature: MessageField::from(f.temperature.map(float_range_to_proto)),
        top_p: MessageField::from(f.top_p.map(float_range_to_proto)),
        top_k: MessageField::from(f.top_k.map(|r| v1::OpenaiIntRangeFeature {
            min: r.min,
            max: r.max,
            default_value: r.default_value,
            ..Default::default()
        })),
        frequency_penalty: MessageField::from(f.frequency_penalty.map(float_range_to_proto)),
        presence_penalty: MessageField::from(f.presence_penalty.map(float_range_to_proto)),
        parallel_tool_calls: MessageField::from(f.parallel_tool_calls.map(bool_feature_to_proto)),
        stop: MessageField::from(f.stop.map(|s| v1::OpenaiStopFeature {
            max_sequences: s.max_sequences,
            ..Default::default()
        })),
        stream: MessageField::from(f.stream.map(bool_feature_to_proto)),
        store: MessageField::from(f.store.map(bool_feature_to_proto)),
        tool_choice: MessageField::from(f.tool_choice.map(tool_choice_feature_to_proto)),
        ..Default::default()
    }
}
