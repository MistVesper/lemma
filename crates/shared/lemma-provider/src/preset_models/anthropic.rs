use lemma_model::{
    AnthropicBoolFeature, AnthropicCacheControl, AnthropicCacheControlFeature, AnthropicCacheTtl,
    AnthropicEffort, AnthropicEffortFeature, AnthropicFeatures, AnthropicFloatRangeFeature,
    AnthropicServiceTier, AnthropicServiceTierFeature, AnthropicStopSequencesFeature,
    AnthropicThinkingDisplay, AnthropicThinkingDisplayFeature, AnthropicThinkingFeature,
    AnthropicThinkingType, AnthropicTokenLimitFeature, AnthropicToolChoice,
    AnthropicToolChoiceFeature, AnthropicWebSearchFeature,
};

use super::build_model;
use crate::provider_model::{ModelFeatures, ProviderModel};

pub(crate) fn anthropic_models() -> Vec<ProviderModel> {
    vec![
        build_model(
            "claude-opus-5-5",
            "Claude Opus 5.5",
            "anthropic",
            1_000_000,
            ModelFeatures::Anthropic(Box::new(claude_features(
                vec![AnthropicThinkingType::Adaptive],
                false,
                AnthropicEffort::Medium,
            ))),
        ),
        build_model(
            "claude-sonnet-5-5",
            "Claude Sonnet 5.5",
            "anthropic",
            1_000_000,
            ModelFeatures::Anthropic(Box::new(claude_features(
                vec![
                    AnthropicThinkingType::Adaptive,
                    AnthropicThinkingType::BetweenTools,
                ],
                false,
                AnthropicEffort::High,
            ))),
        ),
        build_model(
            "claude-fable-5-2",
            "Claude Fable 5.2",
            "anthropic",
            1_000_000,
            ModelFeatures::Anthropic(Box::new(claude_features(
                vec![AnthropicThinkingType::Adaptive],
                false,
                AnthropicEffort::High,
            ))),
        ),
        build_model(
            "claude-haiku-5-5",
            "Claude Haiku 5.5",
            "anthropic",
            1_000_000,
            ModelFeatures::Anthropic(Box::new(claude_features(
                vec![
                    AnthropicThinkingType::Adaptive,
                    AnthropicThinkingType::Disabled,
                ],
                true,
                AnthropicEffort::Medium,
            ))),
        ),
    ]
}

pub(crate) fn deepseek_anthropic_models() -> Vec<ProviderModel> {
    let features = AnthropicFeatures {
        tools: true,
        deepseek_web_search: true,
        stream: Some(stream_on()),
        max_tokens: Some(AnthropicTokenLimitFeature {
            max: 65_536,
            default_value: Some(65_536),
        }),
        effort: Some(AnthropicEffortFeature {
            values: vec![
                AnthropicEffort::Low,
                AnthropicEffort::Medium,
                AnthropicEffort::High,
                AnthropicEffort::Max,
            ],
            default_value: None,
        }),
        thinking: Some(AnthropicThinkingFeature {
            types: vec![
                AnthropicThinkingType::Enabled,
                AnthropicThinkingType::Disabled,
            ],
            default_type: Some(AnthropicThinkingType::Enabled),
        }),
        tool_choice: Some(tool_choice_feature(true)),
        stop_sequences: Some(AnthropicStopSequencesFeature { max_sequences: 16 }),
        temperature: Some(AnthropicFloatRangeFeature {
            min: 0.0,
            max: 2.0,
            default_value: None,
        }),
        top_p: Some(AnthropicFloatRangeFeature {
            min: 0.0,
            max: 1.0,
            default_value: None,
        }),
        ..Default::default()
    };
    vec![
        build_model(
            "deepseek-flash",
            "DeepSeek Flash",
            "deepseek",
            1_000_000,
            ModelFeatures::Anthropic(Box::new(features.clone())),
        ),
        build_model(
            "deepseek-v4-pro",
            "DeepSeek V4 Pro",
            "deepseek",
            1_000_000,
            ModelFeatures::Anthropic(Box::new(features)),
        ),
    ]
}

fn claude_features(
    thinking_types: Vec<AnthropicThinkingType>,
    allows_forced_tool: bool,
    default_effort: AnthropicEffort,
) -> AnthropicFeatures {
    AnthropicFeatures {
        tools: true,
        image_input: true,
        file_input: true,
        stream: Some(stream_on()),
        max_tokens: Some(AnthropicTokenLimitFeature {
            max: 128_000,
            default_value: Some(128_000),
        }),
        effort: Some(AnthropicEffortFeature {
            values: vec![
                AnthropicEffort::Low,
                AnthropicEffort::Medium,
                AnthropicEffort::High,
                AnthropicEffort::Xhigh,
                AnthropicEffort::Max,
            ],
            default_value: Some(default_effort),
        }),
        thinking: Some(AnthropicThinkingFeature {
            types: thinking_types,
            default_type: Some(AnthropicThinkingType::Adaptive),
        }),
        thinking_display: Some(AnthropicThinkingDisplayFeature {
            values: vec![
                AnthropicThinkingDisplay::Summarized,
                AnthropicThinkingDisplay::Omitted,
            ],
            default_value: Some(AnthropicThinkingDisplay::Summarized),
        }),
        web_search: Some(AnthropicWebSearchFeature::default()),
        cache_control: Some(AnthropicCacheControlFeature {
            ttls: vec![AnthropicCacheTtl::M5, AnthropicCacheTtl::H1],
            default_value: Some(AnthropicCacheControl { ttl: None }),
        }),
        tool_choice: Some(tool_choice_feature(allows_forced_tool)),
        disable_parallel_tool_use: Some(AnthropicBoolFeature {
            default_value: None,
        }),
        service_tier: Some(AnthropicServiceTierFeature {
            values: vec![
                AnthropicServiceTier::Auto,
                AnthropicServiceTier::StandardOnly,
            ],
            default_value: None,
        }),
        stop_sequences: Some(AnthropicStopSequencesFeature { max_sequences: 16 }),
        ..Default::default()
    }
}

fn stream_on() -> AnthropicBoolFeature {
    AnthropicBoolFeature {
        default_value: Some(true),
    }
}

fn tool_choice_feature(allows_forced_tool: bool) -> AnthropicToolChoiceFeature {
    let mut values = vec![AnthropicToolChoice::Auto, AnthropicToolChoice::None];
    if allows_forced_tool {
        values.push(AnthropicToolChoice::Any);
        values.push(AnthropicToolChoice::AnyFirstStep);
    }
    AnthropicToolChoiceFeature {
        values,
        default_value: None,
    }
}
