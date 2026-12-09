mod openai;

use lemma_model::{
    OpenaiChatFeatures, OpenaiFloatRangeFeature, OpenaiReasoningEffort,
    OpenaiReasoningEffortFeature, OpenaiStopFeature, OpenaiThinkingFeature, OpenaiThinkingType,
    OpenaiTokenLimitFeature,
};

use crate::provider_model::{ModelFeatures, ProviderModel};

pub(crate) use openai::{openai_chat_models, openai_responses_models};

use openai::{all_tool_choices, stream_on};

pub(crate) fn anthropic_models() -> Vec<ProviderModel> {
    vec![
        build_model(
            "claude-sonnet-4-6",
            "Claude Sonnet 4.6",
            "anthropic",
            1_000_000,
            ModelFeatures::Anthropic { tools: true },
        ),
        build_model(
            "claude-opus-4-6",
            "Claude Opus 4.6",
            "anthropic",
            1_000_000,
            ModelFeatures::Anthropic { tools: true },
        ),
    ]
}

pub(crate) fn gemini_models() -> Vec<ProviderModel> {
    vec![
        build_model(
            "gemini-2.5-pro",
            "Gemini 2.5 Pro",
            "gemini",
            1_048_576,
            ModelFeatures::Gemini { tools: true },
        ),
        build_model(
            "gemini-2.5-flash",
            "Gemini 2.5 Flash",
            "gemini",
            1_048_576,
            ModelFeatures::Gemini { tools: true },
        ),
    ]
}

pub(crate) fn deepseek_anthropic_models() -> Vec<ProviderModel> {
    vec![
        build_model(
            "deepseek-flash",
            "DeepSeek Flash",
            "deepseek",
            1_000_000,
            ModelFeatures::Anthropic { tools: true },
        ),
        build_model(
            "deepseek-v4-pro",
            "DeepSeek V4 Pro",
            "deepseek",
            1_000_000,
            ModelFeatures::Anthropic { tools: true },
        ),
    ]
}

pub(crate) fn deepseek_chat_models() -> Vec<ProviderModel> {
    let features = OpenaiChatFeatures {
        tools: true,
        stream_include_usage: true,
        stream: Some(stream_on()),
        tool_choice: Some(all_tool_choices()),
        thinking: Some(OpenaiThinkingFeature {
            types: vec![OpenaiThinkingType::Enabled, OpenaiThinkingType::Disabled],
            default_type: Some(OpenaiThinkingType::Enabled),
        }),
        reasoning_effort: Some(OpenaiReasoningEffortFeature {
            values: vec![
                OpenaiReasoningEffort::None,
                OpenaiReasoningEffort::Low,
                OpenaiReasoningEffort::High,
                OpenaiReasoningEffort::Max,
            ],
            default_value: None,
        }),
        deepseek_web_search: true,
        max_completion_tokens: Some(OpenaiTokenLimitFeature {
            max: 65_536,
            default_value: None,
        }),
        temperature: Some(OpenaiFloatRangeFeature {
            min: 0.0,
            max: 2.0,
            default_value: None,
        }),
        stop: Some(OpenaiStopFeature { max_sequences: 4 }),
        ..Default::default()
    };
    vec![
        build_model(
            "deepseek-flash",
            "DeepSeek Flash",
            "deepseek",
            1_000_000,
            ModelFeatures::OpenaiChat(Box::new(features.clone())),
        ),
        build_model(
            "deepseek-v4-pro",
            "DeepSeek V4 Pro",
            "deepseek",
            1_000_000,
            ModelFeatures::OpenaiChat(Box::new(features)),
        ),
    ]
}

pub(crate) fn glm_chat_models() -> Vec<ProviderModel> {
    vec![build_model(
        "glm-5",
        "GLM-5",
        "glm",
        200_000,
        ModelFeatures::OpenaiChat(Box::new(OpenaiChatFeatures {
            tools: true,
            stream_include_usage: true,
            stream: Some(stream_on()),
            tool_choice: Some(all_tool_choices()),
            thinking: Some(OpenaiThinkingFeature {
                types: vec![OpenaiThinkingType::Enabled, OpenaiThinkingType::Disabled],
                default_type: Some(OpenaiThinkingType::Enabled),
            }),
            glm_web_search: true,
            max_tokens: Some(OpenaiTokenLimitFeature {
                max: 128_000,
                default_value: None,
            }),
            temperature: Some(OpenaiFloatRangeFeature {
                min: 0.0,
                max: 1.0,
                default_value: None,
            }),
            ..Default::default()
        })),
    )]
}

pub(crate) fn kimi_chat_models() -> Vec<ProviderModel> {
    vec![build_model(
        "kimi-k2.5",
        "Kimi K2.5",
        "kimi",
        262_144,
        ModelFeatures::OpenaiChat(Box::new(OpenaiChatFeatures {
            tools: true,
            stream_include_usage: true,
            stream: Some(stream_on()),
            tool_choice: Some(all_tool_choices()),
            image_input: true,
            video_input: true,
            thinking: Some(OpenaiThinkingFeature {
                types: vec![OpenaiThinkingType::Enabled, OpenaiThinkingType::Disabled],
                default_type: Some(OpenaiThinkingType::Enabled),
            }),
            max_completion_tokens: Some(OpenaiTokenLimitFeature {
                max: 32_768,
                default_value: None,
            }),
            ..Default::default()
        })),
    )]
}

fn build_model(
    id: &str,
    name: &str,
    vendor: &str,
    context_window: u32,
    features: ModelFeatures,
) -> ProviderModel {
    ProviderModel {
        id: id.to_owned(),
        name: name.to_owned(),
        enabled: true,
        context_window: Some(context_window),
        vendor: vendor.to_owned(),
        release_date: String::new(),
        features,
    }
}
