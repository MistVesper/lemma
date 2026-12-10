use buffa::MessageField;

use lemma_model::{
    AnthropicCacheControlFeature, AnthropicEffortFeature, AnthropicFeatures, AnthropicOptions,
    AnthropicServiceTierFeature, AnthropicSpeedFeature, AnthropicStopSequencesFeature,
    AnthropicThinkingDisplayFeature, AnthropicThinkingFeature, AnthropicToolChoiceFeature,
    AnthropicWebSearchFeature,
};
use lemma_proto::lemma::v1;

use crate::anthropic_enums::{
    anthropic_cache_control_from_proto, anthropic_cache_control_to_proto,
    anthropic_cache_ttl_from_proto, anthropic_cache_ttl_to_proto, anthropic_display_from_proto,
    anthropic_display_to_proto, anthropic_effort_from_proto, anthropic_effort_to_proto,
    anthropic_speed_from_proto, anthropic_speed_to_proto, anthropic_thinking_from_proto,
    anthropic_thinking_to_proto, anthropic_tier_from_proto, anthropic_tier_to_proto,
    anthropic_tool_choice_from_proto, anthropic_tool_choice_to_proto,
    anthropic_web_search_options_from_proto, bool_from_proto, bool_to_proto, float_from_proto,
    float_to_proto, int_from_proto, int_to_proto, limit_from_proto, limit_to_proto,
};

pub(crate) fn anthropic_features_from_proto(
    f: &v1::AnthropicFeaturesView<'_>,
) -> AnthropicFeatures {
    AnthropicFeatures {
        tools: f.tools,
        image_input: f.image_input,
        file_input: f.file_input,
        deepseek_web_search: f.deepseek_web_search,
        stream: f.stream.as_option().map(bool_from_proto),
        max_tokens: f.max_tokens.as_option().map(limit_from_proto),
        effort: f.effort.as_option().map(|e| AnthropicEffortFeature {
            values: e
                .values
                .iter()
                .filter_map(|v| v.as_known().and_then(anthropic_effort_from_proto))
                .collect(),
            default_value: e
                .default_value
                .and_then(|v| v.as_known())
                .and_then(anthropic_effort_from_proto),
        }),
        thinking: f.thinking.as_option().map(|t| AnthropicThinkingFeature {
            types: t
                .types
                .iter()
                .filter_map(|v| v.as_known().and_then(anthropic_thinking_from_proto))
                .collect(),
            default_type: t
                .default_type
                .and_then(|v| v.as_known())
                .and_then(anthropic_thinking_from_proto),
        }),
        thinking_display: f
            .thinking_display
            .as_option()
            .map(|d| AnthropicThinkingDisplayFeature {
                values: d
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(anthropic_display_from_proto))
                    .collect(),
                default_value: d
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(anthropic_display_from_proto),
            }),
        thinking_budget_tokens: f.thinking_budget_tokens.as_option().map(int_from_proto),
        web_search: f.web_search.as_option().map(|w| AnthropicWebSearchFeature {
            max_uses_limit: w.max_uses_limit,
            default_max_uses: w.default_max_uses,
        }),
        cache_control: f
            .cache_control
            .as_option()
            .map(|c| AnthropicCacheControlFeature {
                ttls: c
                    .ttls
                    .iter()
                    .filter_map(|t| t.as_known().and_then(anthropic_cache_ttl_from_proto))
                    .collect(),
                default_value: c
                    .default_value
                    .as_option()
                    .map(anthropic_cache_control_from_proto),
            }),
        tool_choice: f
            .tool_choice
            .as_option()
            .map(|c| AnthropicToolChoiceFeature {
                values: c
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(anthropic_tool_choice_from_proto))
                    .collect(),
                default_value: c
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(anthropic_tool_choice_from_proto),
            }),
        disable_parallel_tool_use: f.disable_parallel_tool_use.as_option().map(bool_from_proto),
        service_tier: f
            .service_tier
            .as_option()
            .map(|s| AnthropicServiceTierFeature {
                values: s
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(anthropic_tier_from_proto))
                    .collect(),
                default_value: s
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(anthropic_tier_from_proto),
            }),
        speed: f.speed.as_option().map(|s| AnthropicSpeedFeature {
            values: s
                .values
                .iter()
                .filter_map(|v| v.as_known().and_then(anthropic_speed_from_proto))
                .collect(),
            default_value: s
                .default_value
                .and_then(|v| v.as_known())
                .and_then(anthropic_speed_from_proto),
        }),
        stop_sequences: f
            .stop_sequences
            .as_option()
            .map(|s| AnthropicStopSequencesFeature {
                max_sequences: s.max_sequences,
            }),
        temperature: f.temperature.as_option().map(float_from_proto),
        top_p: f.top_p.as_option().map(float_from_proto),
        top_k: f.top_k.as_option().map(int_from_proto),
    }
}

pub(crate) fn anthropic_features_to_proto(f: AnthropicFeatures) -> v1::AnthropicFeatures {
    v1::AnthropicFeatures {
        tools: f.tools,
        image_input: f.image_input,
        file_input: f.file_input,
        deepseek_web_search: f.deepseek_web_search,
        stream: MessageField::from(f.stream.map(bool_to_proto)),
        max_tokens: MessageField::from(f.max_tokens.map(limit_to_proto)),
        effort: MessageField::from(f.effort.map(|e| {
            v1::AnthropicEffortFeature {
                values: e
                    .values
                    .into_iter()
                    .map(|v| anthropic_effort_to_proto(v).into())
                    .collect(),
                default_value: e.default_value.map(|v| anthropic_effort_to_proto(v).into()),
                ..Default::default()
            }
        })),
        thinking: MessageField::from(f.thinking.map(|t| {
            v1::AnthropicThinkingFeature {
                types: t
                    .types
                    .into_iter()
                    .map(|v| anthropic_thinking_to_proto(v).into())
                    .collect(),
                default_type: t
                    .default_type
                    .map(|v| anthropic_thinking_to_proto(v).into()),
                ..Default::default()
            }
        })),
        thinking_display: MessageField::from(f.thinking_display.map(|d| {
            v1::AnthropicThinkingDisplayFeature {
                values: d
                    .values
                    .into_iter()
                    .map(|v| anthropic_display_to_proto(v).into())
                    .collect(),
                default_value: d
                    .default_value
                    .map(|v| anthropic_display_to_proto(v).into()),
                ..Default::default()
            }
        })),
        thinking_budget_tokens: MessageField::from(f.thinking_budget_tokens.map(int_to_proto)),
        web_search: MessageField::from(f.web_search.map(|w| v1::AnthropicWebSearchFeature {
            max_uses_limit: w.max_uses_limit,
            default_max_uses: w.default_max_uses,
            ..Default::default()
        })),
        cache_control: MessageField::from(f.cache_control.map(|c| {
            v1::AnthropicCacheControlFeature {
                ttls: c
                    .ttls
                    .into_iter()
                    .map(|t| anthropic_cache_ttl_to_proto(t).into())
                    .collect(),
                default_value: MessageField::from(
                    c.default_value.map(anthropic_cache_control_to_proto),
                ),
                ..Default::default()
            }
        })),
        tool_choice: MessageField::from(f.tool_choice.map(|c| {
            v1::AnthropicToolChoiceFeature {
                values: c
                    .values
                    .into_iter()
                    .map(|v| anthropic_tool_choice_to_proto(v).into())
                    .collect(),
                default_value: c
                    .default_value
                    .map(|v| anthropic_tool_choice_to_proto(v).into()),
                ..Default::default()
            }
        })),
        disable_parallel_tool_use: MessageField::from(
            f.disable_parallel_tool_use.map(bool_to_proto),
        ),
        service_tier: MessageField::from(f.service_tier.map(|s| {
            v1::AnthropicServiceTierFeature {
                values: s
                    .values
                    .into_iter()
                    .map(|v| anthropic_tier_to_proto(v).into())
                    .collect(),
                default_value: s.default_value.map(|v| anthropic_tier_to_proto(v).into()),
                ..Default::default()
            }
        })),
        speed: MessageField::from(f.speed.map(|s| {
            v1::AnthropicSpeedFeature {
                values: s
                    .values
                    .into_iter()
                    .map(|v| anthropic_speed_to_proto(v).into())
                    .collect(),
                default_value: s.default_value.map(|v| anthropic_speed_to_proto(v).into()),
                ..Default::default()
            }
        })),
        stop_sequences: MessageField::from(f.stop_sequences.map(|s| {
            v1::AnthropicStopSequencesFeature {
                max_sequences: s.max_sequences,
                ..Default::default()
            }
        })),
        temperature: MessageField::from(f.temperature.map(float_to_proto)),
        top_p: MessageField::from(f.top_p.map(float_to_proto)),
        top_k: MessageField::from(f.top_k.map(int_to_proto)),
        ..Default::default()
    }
}

pub(crate) fn anthropic_options_from_proto(o: &v1::AnthropicOptionsView<'_>) -> AnthropicOptions {
    AnthropicOptions {
        stream: o.stream,
        max_tokens: o.max_tokens,
        effort: o
            .effort
            .and_then(|v| v.as_known())
            .and_then(anthropic_effort_from_proto),
        thinking: o
            .thinking
            .and_then(|v| v.as_known())
            .and_then(anthropic_thinking_from_proto),
        thinking_display: o
            .thinking_display
            .and_then(|v| v.as_known())
            .and_then(anthropic_display_from_proto),
        thinking_budget_tokens: o.thinking_budget_tokens,
        web_search: o
            .web_search
            .as_option()
            .map(anthropic_web_search_options_from_proto),
        deepseek_web_search: o.deepseek_web_search,
        cache_control: o
            .cache_control
            .as_option()
            .map(anthropic_cache_control_from_proto),
        tool_choice: o
            .tool_choice
            .and_then(|v| v.as_known())
            .and_then(anthropic_tool_choice_from_proto),
        disable_parallel_tool_use: o.disable_parallel_tool_use,
        service_tier: o
            .service_tier
            .and_then(|v| v.as_known())
            .and_then(anthropic_tier_from_proto),
        speed: o
            .speed
            .and_then(|v| v.as_known())
            .and_then(anthropic_speed_from_proto),
        stop_sequences: o.stop_sequences.iter().map(|s| (*s).to_owned()).collect(),
        temperature: o.temperature,
        top_p: o.top_p,
        top_k: o.top_k,
    }
}
