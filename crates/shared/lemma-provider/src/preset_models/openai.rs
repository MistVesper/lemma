use lemma_model::{
    OpenaiBoolFeature, OpenaiChatFeatures, OpenaiPromptCacheRetention,
    OpenaiPromptCacheRetentionFeature, OpenaiReasoningContext, OpenaiReasoningContextFeature,
    OpenaiReasoningEffort, OpenaiReasoningEffortFeature, OpenaiReasoningMode,
    OpenaiReasoningModeFeature, OpenaiReasoningSummary, OpenaiReasoningSummaryFeature,
    OpenaiResponsesFeatures, OpenaiResponsesServiceTier, OpenaiResponsesServiceTierFeature,
    OpenaiSearchContextSize, OpenaiServiceTier, OpenaiServiceTierFeature, OpenaiTokenLimitFeature,
    OpenaiToolChoice, OpenaiToolChoiceFeature, OpenaiVerbosity, OpenaiVerbosityFeature,
    OpenaiWebSearchOptionsFeature,
};

use super::build_model;
use crate::provider_model::{ModelFeatures, ProviderModel};

pub(crate) fn openai_responses_models() -> Vec<ProviderModel> {
    vec![
        build_model(
            "gpt-5.4",
            "GPT-5.4",
            "openai",
            1_048_576,
            ModelFeatures::OpenaiResponses(Box::new(openai_responses_reasoning_features())),
        ),
        build_model(
            "gpt-5.4-mini",
            "GPT-5.4 Mini",
            "openai",
            400_000,
            ModelFeatures::OpenaiResponses(Box::new(openai_responses_reasoning_features())),
        ),
    ]
}

pub(crate) fn openai_chat_models() -> Vec<ProviderModel> {
    vec![
        build_model(
            "gpt-5.4",
            "GPT-5.4",
            "openai",
            1_048_576,
            ModelFeatures::OpenaiChat(Box::new(openai_chat_reasoning_features())),
        ),
        build_model(
            "gpt-5.4-mini",
            "GPT-5.4 Mini",
            "openai",
            400_000,
            ModelFeatures::OpenaiChat(Box::new(openai_chat_reasoning_features())),
        ),
        build_model(
            "gpt-4o-search-preview",
            "GPT-4o Search Preview",
            "openai",
            128_000,
            ModelFeatures::OpenaiChat(Box::new(OpenaiChatFeatures {
                stream_include_usage: true,
                stream: Some(stream_on()),
                store: Some(store_off()),
                web_search_options: Some(openai_web_search_feature()),
                max_completion_tokens: Some(OpenaiTokenLimitFeature {
                    max: 16_384,
                    default_value: None,
                }),
                ..Default::default()
            })),
        ),
    ]
}

pub(super) fn stream_on() -> OpenaiBoolFeature {
    OpenaiBoolFeature {
        default_value: Some(true),
    }
}

pub(super) fn store_off() -> OpenaiBoolFeature {
    OpenaiBoolFeature {
        default_value: Some(false),
    }
}

pub(super) fn all_tool_choices() -> OpenaiToolChoiceFeature {
    OpenaiToolChoiceFeature {
        values: vec![
            OpenaiToolChoice::Auto,
            OpenaiToolChoice::None,
            OpenaiToolChoice::Required,
            OpenaiToolChoice::RequiredFirstStep,
        ],
        default_value: None,
    }
}

fn openai_web_search_feature() -> OpenaiWebSearchOptionsFeature {
    OpenaiWebSearchOptionsFeature {
        context_sizes: vec![
            OpenaiSearchContextSize::Low,
            OpenaiSearchContextSize::Medium,
            OpenaiSearchContextSize::High,
        ],
        default_context_size: Some(OpenaiSearchContextSize::Medium),
    }
}

fn openai_effort_feature() -> OpenaiReasoningEffortFeature {
    OpenaiReasoningEffortFeature {
        values: vec![
            OpenaiReasoningEffort::None,
            OpenaiReasoningEffort::Low,
            OpenaiReasoningEffort::Medium,
            OpenaiReasoningEffort::High,
            OpenaiReasoningEffort::Xhigh,
        ],
        default_value: Some(OpenaiReasoningEffort::Medium),
    }
}

fn openai_verbosity_feature() -> OpenaiVerbosityFeature {
    OpenaiVerbosityFeature {
        values: vec![
            OpenaiVerbosity::Low,
            OpenaiVerbosity::Medium,
            OpenaiVerbosity::High,
        ],
        default_value: None,
    }
}

fn openai_retention_feature() -> OpenaiPromptCacheRetentionFeature {
    OpenaiPromptCacheRetentionFeature {
        values: vec![
            OpenaiPromptCacheRetention::InMemory,
            OpenaiPromptCacheRetention::H24,
        ],
        default_value: None,
    }
}

fn openai_responses_reasoning_features() -> OpenaiResponsesFeatures {
    OpenaiResponsesFeatures {
        tools: true,
        encrypted_reasoning: true,
        prompt_cache_key: true,
        image_input: true,
        file_input: true,
        stream: Some(stream_on()),
        store: Some(store_off()),
        reasoning_effort: Some(openai_effort_feature()),
        reasoning_summary: Some(OpenaiReasoningSummaryFeature {
            values: vec![
                OpenaiReasoningSummary::Auto,
                OpenaiReasoningSummary::Concise,
                OpenaiReasoningSummary::Detailed,
            ],
            default_value: Some(OpenaiReasoningSummary::Auto),
        }),
        reasoning_context: Some(OpenaiReasoningContextFeature {
            values: vec![
                OpenaiReasoningContext::Auto,
                OpenaiReasoningContext::CurrentTurn,
                OpenaiReasoningContext::AllTurns,
            ],
            default_value: None,
        }),
        reasoning_mode: Some(OpenaiReasoningModeFeature {
            values: vec![OpenaiReasoningMode::Standard, OpenaiReasoningMode::Pro],
            default_value: None,
        }),
        service_tier: Some(OpenaiResponsesServiceTierFeature {
            values: vec![
                OpenaiResponsesServiceTier::Auto,
                OpenaiResponsesServiceTier::Default,
                OpenaiResponsesServiceTier::Flex,
                OpenaiResponsesServiceTier::Priority,
                OpenaiResponsesServiceTier::Fast,
            ],
            default_value: None,
        }),
        web_search: Some(openai_web_search_feature()),
        tool_choice: Some(all_tool_choices()),
        max_output_tokens: Some(OpenaiTokenLimitFeature {
            max: 128_000,
            default_value: None,
        }),
        max_tool_calls: Some(OpenaiTokenLimitFeature {
            max: 32,
            default_value: None,
        }),
        text_verbosity: Some(openai_verbosity_feature()),
        prompt_cache_retention: Some(openai_retention_feature()),
        parallel_tool_calls: Some(OpenaiBoolFeature {
            default_value: None,
        }),
        ..Default::default()
    }
}

fn openai_chat_reasoning_features() -> OpenaiChatFeatures {
    OpenaiChatFeatures {
        tools: true,
        developer_role: true,
        stream_include_usage: true,
        prompt_cache_key: true,
        image_input: true,
        file_input: true,
        stream: Some(stream_on()),
        store: Some(store_off()),
        reasoning_effort: Some(openai_effort_feature()),
        service_tier: Some(OpenaiServiceTierFeature {
            values: vec![
                OpenaiServiceTier::Auto,
                OpenaiServiceTier::Default,
                OpenaiServiceTier::Flex,
                OpenaiServiceTier::Priority,
                OpenaiServiceTier::Fast,
            ],
            default_value: None,
        }),
        tool_choice: Some(all_tool_choices()),
        max_completion_tokens: Some(OpenaiTokenLimitFeature {
            max: 128_000,
            default_value: None,
        }),
        verbosity: Some(openai_verbosity_feature()),
        prompt_cache_retention: Some(openai_retention_feature()),
        parallel_tool_calls: Some(OpenaiBoolFeature {
            default_value: None,
        }),
        ..Default::default()
    }
}
