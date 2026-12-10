use buffa::MessageField;

use lemma_model::{
    GeminiFeatures, GeminiFunctionCallingModeFeature, GeminiMediaResolutionFeature, GeminiOptions,
    GeminiServiceTierFeature, GeminiStopSequencesFeature, GeminiThinkingLevelFeature,
};
use lemma_proto::lemma::v1;

use crate::gemini_enums::{
    bool_from_proto, bool_to_proto, budget_from_proto, budget_to_proto, float_from_proto,
    float_to_proto, gemini_fc_mode_from_proto, gemini_fc_mode_to_proto,
    gemini_media_res_from_proto, gemini_media_res_to_proto, gemini_thinking_level_from_proto,
    gemini_thinking_level_to_proto, gemini_tier_from_proto, gemini_tier_to_proto, int_from_proto,
    int_to_proto, limit_from_proto, limit_to_proto, seed_from_proto, seed_to_proto,
};

pub(crate) fn gemini_features_from_proto(f: &v1::GeminiFeaturesView<'_>) -> GeminiFeatures {
    GeminiFeatures {
        tools: f.tools,
        image_input: f.image_input,
        audio_input: f.audio_input,
        file_input: f.file_input,
        video_input: f.video_input,
        google_search: f.google_search,
        url_context: f.url_context,
        stream: f.stream.as_option().map(bool_from_proto),
        store: f.store.as_option().map(bool_from_proto),
        thinking_level: f
            .thinking_level
            .as_option()
            .map(|t| GeminiThinkingLevelFeature {
                values: t
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(gemini_thinking_level_from_proto))
                    .collect(),
                default_value: t
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(gemini_thinking_level_from_proto),
            }),
        thinking_budget: f.thinking_budget.as_option().map(budget_from_proto),
        include_thoughts: f.include_thoughts.as_option().map(bool_from_proto),
        service_tier: f
            .service_tier
            .as_option()
            .map(|s| GeminiServiceTierFeature {
                values: s
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(gemini_tier_from_proto))
                    .collect(),
                default_value: s
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(gemini_tier_from_proto),
            }),
        max_output_tokens: f.max_output_tokens.as_option().map(limit_from_proto),
        function_calling_mode: f.function_calling_mode.as_option().map(|m| {
            GeminiFunctionCallingModeFeature {
                values: m
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(gemini_fc_mode_from_proto))
                    .collect(),
                default_value: m
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(gemini_fc_mode_from_proto),
            }
        }),
        temperature: f.temperature.as_option().map(float_from_proto),
        top_p: f.top_p.as_option().map(float_from_proto),
        top_k: f.top_k.as_option().map(int_from_proto),
        stop_sequences: f
            .stop_sequences
            .as_option()
            .map(|s| GeminiStopSequencesFeature {
                max_sequences: s.max_sequences,
            }),
        presence_penalty: f.presence_penalty.as_option().map(float_from_proto),
        frequency_penalty: f.frequency_penalty.as_option().map(float_from_proto),
        seed: f.seed.as_option().map(seed_from_proto),
        media_resolution: f
            .media_resolution
            .as_option()
            .map(|m| GeminiMediaResolutionFeature {
                values: m
                    .values
                    .iter()
                    .filter_map(|v| v.as_known().and_then(gemini_media_res_from_proto))
                    .collect(),
                default_value: m
                    .default_value
                    .and_then(|v| v.as_known())
                    .and_then(gemini_media_res_from_proto),
            }),
    }
}

pub(crate) fn gemini_features_to_proto(f: GeminiFeatures) -> v1::GeminiFeatures {
    v1::GeminiFeatures {
        tools: f.tools,
        image_input: f.image_input,
        audio_input: f.audio_input,
        file_input: f.file_input,
        video_input: f.video_input,
        google_search: f.google_search,
        url_context: f.url_context,
        stream: MessageField::from(f.stream.map(bool_to_proto)),
        store: MessageField::from(f.store.map(bool_to_proto)),
        thinking_level: MessageField::from(f.thinking_level.map(|t| {
            v1::GeminiThinkingLevelFeature {
                values: t
                    .values
                    .into_iter()
                    .map(|v| gemini_thinking_level_to_proto(v).into())
                    .collect(),
                default_value: t
                    .default_value
                    .map(|v| gemini_thinking_level_to_proto(v).into()),
                ..Default::default()
            }
        })),
        thinking_budget: MessageField::from(f.thinking_budget.map(budget_to_proto)),
        include_thoughts: MessageField::from(f.include_thoughts.map(bool_to_proto)),
        service_tier: MessageField::from(f.service_tier.map(|s| {
            v1::GeminiServiceTierFeature {
                values: s
                    .values
                    .into_iter()
                    .map(|v| gemini_tier_to_proto(v).into())
                    .collect(),
                default_value: s.default_value.map(|v| gemini_tier_to_proto(v).into()),
                ..Default::default()
            }
        })),
        max_output_tokens: MessageField::from(f.max_output_tokens.map(limit_to_proto)),
        function_calling_mode: MessageField::from(f.function_calling_mode.map(|m| {
            v1::GeminiFunctionCallingModeFeature {
                values: m
                    .values
                    .into_iter()
                    .map(|v| gemini_fc_mode_to_proto(v).into())
                    .collect(),
                default_value: m.default_value.map(|v| gemini_fc_mode_to_proto(v).into()),
                ..Default::default()
            }
        })),
        temperature: MessageField::from(f.temperature.map(float_to_proto)),
        top_p: MessageField::from(f.top_p.map(float_to_proto)),
        top_k: MessageField::from(f.top_k.map(int_to_proto)),
        stop_sequences: MessageField::from(f.stop_sequences.map(|s| {
            v1::GeminiStopSequencesFeature {
                max_sequences: s.max_sequences,
                ..Default::default()
            }
        })),
        presence_penalty: MessageField::from(f.presence_penalty.map(float_to_proto)),
        frequency_penalty: MessageField::from(f.frequency_penalty.map(float_to_proto)),
        seed: MessageField::from(f.seed.map(seed_to_proto)),
        media_resolution: MessageField::from(f.media_resolution.map(|m| {
            v1::GeminiMediaResolutionFeature {
                values: m
                    .values
                    .into_iter()
                    .map(|v| gemini_media_res_to_proto(v).into())
                    .collect(),
                default_value: m.default_value.map(|v| gemini_media_res_to_proto(v).into()),
                ..Default::default()
            }
        })),
        ..Default::default()
    }
}

pub(crate) fn gemini_options_from_proto(o: &v1::GeminiOptionsView<'_>) -> GeminiOptions {
    GeminiOptions {
        stream: o.stream,
        store: o.store,
        thinking_level: o
            .thinking_level
            .and_then(|v| v.as_known())
            .and_then(gemini_thinking_level_from_proto),
        thinking_budget: o.thinking_budget,
        include_thoughts: o.include_thoughts,
        service_tier: o
            .service_tier
            .and_then(|v| v.as_known())
            .and_then(gemini_tier_from_proto),
        max_output_tokens: o.max_output_tokens,
        function_calling_mode: o
            .function_calling_mode
            .and_then(|v| v.as_known())
            .and_then(gemini_fc_mode_from_proto),
        google_search: o.google_search,
        url_context: o.url_context,
        temperature: o.temperature,
        top_p: o.top_p,
        top_k: o.top_k,
        stop_sequences: o.stop_sequences.iter().map(|s| (*s).to_owned()).collect(),
        presence_penalty: o.presence_penalty,
        frequency_penalty: o.frequency_penalty,
        seed: o.seed,
        media_resolution: o
            .media_resolution
            .and_then(|v| v.as_known())
            .and_then(gemini_media_res_from_proto),
    }
}
