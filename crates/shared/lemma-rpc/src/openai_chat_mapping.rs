use buffa::MessageField;

use lemma_model::{
    OpenaiBoolFeature, OpenaiChatFeatures, OpenaiFloatRangeFeature, OpenaiIntRangeFeature,
    OpenaiPromptCacheOptionsFeature, OpenaiPromptCacheRetentionFeature,
    OpenaiReasoningEffortFeature, OpenaiServiceTierFeature, OpenaiStopFeature,
    OpenaiThinkingFeature, OpenaiTokenLimitFeature, OpenaiVerbosityFeature,
    OpenaiWebSearchOptionsFeature,
};
use lemma_proto::lemma::v1;

use crate::openai_chat_enums::{
    cache_ttl_from_proto, cache_ttl_to_proto, context_size_from_proto, context_size_to_proto,
    effort_from_proto, effort_to_proto, retention_from_proto, retention_to_proto,
    thinking_from_proto, thinking_to_proto, tier_from_proto, tier_to_proto, verbosity_from_proto,
    verbosity_to_proto,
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
            .map(|r| OpenaiReasoningEffortFeature {
                values: r
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(effort_from_proto))
                    .collect(),
                default_value: r
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(effort_from_proto),
            }),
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
        enable_thinking: f.enable_thinking.as_option().map(|b| OpenaiBoolFeature {
            default_value: b.default_value,
        }),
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
        web_search_options: f.web_search_options.as_option().map(|w| {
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
        }),
        deepseek_web_search: f.deepseek_web_search,
        glm_web_search: f.glm_web_search,
        max_completion_tokens: f.max_completion_tokens.as_option().map(|l| {
            OpenaiTokenLimitFeature {
                max: l.max,
                default_value: l.default_value,
            }
        }),
        max_tokens: f.max_tokens.as_option().map(|l| OpenaiTokenLimitFeature {
            max: l.max,
            default_value: l.default_value,
        }),
        verbosity: f.verbosity.as_option().map(|v| OpenaiVerbosityFeature {
            values: v
                .values
                .iter()
                .filter_map(|x| x.as_known().and_then(verbosity_from_proto))
                .collect(),
            default_value: v
                .default_value
                .and_then(|x| x.as_known())
                .and_then(verbosity_from_proto),
        }),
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
        prompt_cache_retention: f.prompt_cache_retention.as_option().map(|p| {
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
        }),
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
            .map(|b| OpenaiBoolFeature {
                default_value: b.default_value,
            }),
        stop: f.stop.as_option().map(|s| OpenaiStopFeature {
            max_sequences: s.max_sequences,
        }),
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
        reasoning_effort: MessageField::from(f.reasoning_effort.map(|r| {
            v1::OpenaiReasoningEffortFeature {
                values: r
                    .values
                    .into_iter()
                    .map(|v| effort_to_proto(v).into())
                    .collect(),
                default_value: r.default_value.map(|v| effort_to_proto(v).into()),
                ..Default::default()
            }
        })),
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
        enable_thinking: MessageField::from(f.enable_thinking.map(|b| v1::OpenaiBoolFeature {
            default_value: b.default_value,
            ..Default::default()
        })),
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
        web_search_options: MessageField::from(f.web_search_options.map(|w| {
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
        })),
        deepseek_web_search: f.deepseek_web_search,
        glm_web_search: f.glm_web_search,
        max_completion_tokens: MessageField::from(
            f.max_completion_tokens.map(token_limit_to_proto),
        ),
        max_tokens: MessageField::from(f.max_tokens.map(token_limit_to_proto)),
        verbosity: MessageField::from(f.verbosity.map(|v| {
            v1::OpenaiVerbosityFeature {
                values: v
                    .values
                    .into_iter()
                    .map(|x| verbosity_to_proto(x).into())
                    .collect(),
                default_value: v.default_value.map(|x| verbosity_to_proto(x).into()),
                ..Default::default()
            }
        })),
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
        prompt_cache_retention: MessageField::from(f.prompt_cache_retention.map(|p| {
            v1::OpenaiPromptCacheRetentionFeature {
                values: p
                    .values
                    .into_iter()
                    .map(|v| retention_to_proto(v).into())
                    .collect(),
                default_value: p.default_value.map(|v| retention_to_proto(v).into()),
                ..Default::default()
            }
        })),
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
        parallel_tool_calls: MessageField::from(f.parallel_tool_calls.map(|b| {
            v1::OpenaiBoolFeature {
                default_value: b.default_value,
                ..Default::default()
            }
        })),
        stop: MessageField::from(f.stop.map(|s| v1::OpenaiStopFeature {
            max_sequences: s.max_sequences,
            ..Default::default()
        })),
        ..Default::default()
    }
}

fn token_limit_to_proto(l: OpenaiTokenLimitFeature) -> v1::OpenaiTokenLimitFeature {
    v1::OpenaiTokenLimitFeature {
        max: l.max,
        default_value: l.default_value,
        ..Default::default()
    }
}

fn float_range_from_proto(r: &v1::OpenaiFloatRangeFeatureView<'_>) -> OpenaiFloatRangeFeature {
    OpenaiFloatRangeFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
    }
}

fn float_range_to_proto(r: OpenaiFloatRangeFeature) -> v1::OpenaiFloatRangeFeature {
    v1::OpenaiFloatRangeFeature {
        min: r.min,
        max: r.max,
        default_value: r.default_value,
        ..Default::default()
    }
}
