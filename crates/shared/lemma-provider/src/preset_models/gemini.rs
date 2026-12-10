use lemma_model::{
    GeminiBoolFeature, GeminiFeatures, GeminiFunctionCallingMode, GeminiFunctionCallingModeFeature,
    GeminiThinkingLevel, GeminiThinkingLevelFeature, GeminiTokenLimitFeature,
};

use super::build_model;
use crate::provider_model::{ModelFeatures, ProviderModel};

pub(crate) fn gemini_models() -> Vec<ProviderModel> {
    vec![
        build_model(
            "gemini-4-carbon",
            "Gemini 4 Carbon",
            "gemini",
            1_048_576,
            ModelFeatures::Gemini(Box::new(gemini_thinking_features(
                vec![
                    GeminiThinkingLevel::Low,
                    GeminiThinkingLevel::Medium,
                    GeminiThinkingLevel::High,
                ],
                GeminiThinkingLevel::Medium,
            ))),
        ),
        build_model(
            "gemini-4-neon",
            "Gemini 4 Neon",
            "gemini",
            1_048_576,
            ModelFeatures::Gemini(Box::new(gemini_thinking_features(
                vec![
                    GeminiThinkingLevel::Low,
                    GeminiThinkingLevel::Medium,
                    GeminiThinkingLevel::High,
                    GeminiThinkingLevel::Xhigh,
                ],
                GeminiThinkingLevel::High,
            ))),
        ),
        build_model(
            "gemini-4-hydrogen",
            "Gemini 4 Hydrogen",
            "gemini",
            1_048_576,
            ModelFeatures::Gemini(Box::new(gemini_thinking_features(
                vec![
                    GeminiThinkingLevel::Low,
                    GeminiThinkingLevel::Medium,
                    GeminiThinkingLevel::High,
                    GeminiThinkingLevel::Xhigh,
                ],
                GeminiThinkingLevel::High,
            ))),
        ),
        build_model(
            "gemini-3.5-flash-lite",
            "Gemini 3.5 Flash-Lite",
            "gemini",
            1_048_576,
            ModelFeatures::Gemini(Box::new(gemini_thinking_features(
                vec![
                    GeminiThinkingLevel::Minimal,
                    GeminiThinkingLevel::Low,
                    GeminiThinkingLevel::Medium,
                    GeminiThinkingLevel::High,
                ],
                GeminiThinkingLevel::Minimal,
            ))),
        ),
    ]
}

fn gemini_thinking_features(
    levels: Vec<GeminiThinkingLevel>,
    default_level: GeminiThinkingLevel,
) -> GeminiFeatures {
    GeminiFeatures {
        tools: true,
        image_input: true,
        audio_input: true,
        file_input: true,
        video_input: true,
        google_search: true,
        url_context: true,
        stream: Some(GeminiBoolFeature {
            default_value: Some(true),
        }),
        store: Some(GeminiBoolFeature {
            default_value: Some(false),
        }),
        thinking_level: Some(GeminiThinkingLevelFeature {
            values: levels,
            default_value: Some(default_level),
        }),
        include_thoughts: Some(GeminiBoolFeature {
            default_value: Some(true),
        }),
        max_output_tokens: Some(GeminiTokenLimitFeature {
            max: 65_536,
            default_value: Some(65_536),
        }),
        function_calling_mode: Some(GeminiFunctionCallingModeFeature {
            values: vec![
                GeminiFunctionCallingMode::Auto,
                GeminiFunctionCallingMode::None,
                GeminiFunctionCallingMode::Any,
                GeminiFunctionCallingMode::Validated,
                GeminiFunctionCallingMode::AnyFirstStep,
            ],
            default_value: None,
        }),
        ..Default::default()
    }
}
