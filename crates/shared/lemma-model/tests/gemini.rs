//! Layer-1 capability intersection, clamping, and wire-string tests for Gemini `generateContent`.

use lemma_model::{
    GeminiBoolFeature, GeminiFeatures, GeminiFloatRangeFeature, GeminiFunctionCallingMode,
    GeminiFunctionCallingModeFeature, GeminiIntRangeFeature, GeminiMediaResolution,
    GeminiMediaResolutionFeature, GeminiOptions, GeminiSeedFeature, GeminiServiceTier,
    GeminiServiceTierFeature, GeminiStopSequencesFeature, GeminiThinkingBudgetFeature,
    GeminiThinkingLevel, GeminiThinkingLevelFeature, GeminiTokenLimitFeature, WebSearchMode,
};

fn full_features() -> GeminiFeatures {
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
            values: vec![
                GeminiThinkingLevel::Low,
                GeminiThinkingLevel::Medium,
                GeminiThinkingLevel::High,
                GeminiThinkingLevel::Xhigh,
            ],
            default_value: Some(GeminiThinkingLevel::High),
        }),
        thinking_budget: Some(GeminiThinkingBudgetFeature {
            min: -1,
            max: 32_768,
            default_value: Some(4096),
        }),
        include_thoughts: Some(GeminiBoolFeature {
            default_value: Some(true),
        }),
        service_tier: Some(GeminiServiceTierFeature {
            values: vec![
                GeminiServiceTier::Standard,
                GeminiServiceTier::Flex,
                GeminiServiceTier::Priority,
            ],
            default_value: None,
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
        temperature: Some(GeminiFloatRangeFeature {
            min: 0.0,
            max: 2.0,
            default_value: Some(1.0),
        }),
        top_p: Some(GeminiFloatRangeFeature {
            min: 0.0,
            max: 1.0,
            default_value: None,
        }),
        top_k: Some(GeminiIntRangeFeature {
            min: 1,
            max: 64,
            default_value: None,
        }),
        stop_sequences: Some(GeminiStopSequencesFeature { max_sequences: 5 }),
        presence_penalty: Some(GeminiFloatRangeFeature {
            min: -2.0,
            max: 2.0,
            default_value: None,
        }),
        frequency_penalty: Some(GeminiFloatRangeFeature {
            min: -2.0,
            max: 2.0,
            default_value: None,
        }),
        seed: Some(GeminiSeedFeature {
            default_value: None,
        }),
        media_resolution: Some(GeminiMediaResolutionFeature {
            values: vec![
                GeminiMediaResolution::Low,
                GeminiMediaResolution::Medium,
                GeminiMediaResolution::High,
            ],
            default_value: None,
        }),
    }
}

#[test]
fn defaults_populate_when_options_absent_and_exclude_conflicting_budget() {
    let features = full_features();
    let resolved = features.resolve(WebSearchMode::Builtin, None);
    assert!(resolved.tool_calling);
    assert!(resolved.thinking_enabled);
    assert!(resolved.builtin_web_search);
    assert!(resolved.builtin_web_fetch);
    assert_eq!(resolved.request.options.stream, Some(true));
    assert_eq!(resolved.request.options.store, Some(false));
    assert_eq!(
        resolved.request.options.thinking_level,
        Some(GeminiThinkingLevel::High)
    );
    assert_eq!(
        resolved.request.options.thinking_budget, None,
        "thinking_budget suppressed when thinking_level resolves"
    );
    assert_eq!(resolved.request.options.include_thoughts, Some(true));
    assert_eq!(resolved.request.options.max_output_tokens, Some(65_536));
    assert!(resolved.request.options.google_search);
    assert!(resolved.request.options.url_context);
    assert_eq!(resolved.request.options.service_tier, None);
}

#[test]
fn caller_options_respect_switches_clamp_ranges_and_filter_subsets() {
    let mut features = full_features();
    features.thinking_level = Some(GeminiThinkingLevelFeature {
        values: vec![GeminiThinkingLevel::Low, GeminiThinkingLevel::Medium],
        default_value: Some(GeminiThinkingLevel::Medium),
    });
    let caller = GeminiOptions {
        stream: None,
        store: Some(true),
        thinking_level: Some(GeminiThinkingLevel::Minimal),
        thinking_budget: Some(99_999),
        include_thoughts: Some(false),
        service_tier: Some(GeminiServiceTier::Flex),
        max_output_tokens: Some(200_000),
        function_calling_mode: Some(GeminiFunctionCallingMode::AnyFirstStep),
        google_search: true,
        url_context: true,
        temperature: Some(3.5),
        top_p: Some(-0.5),
        top_k: Some(120),
        stop_sequences: vec![
            "s1".to_owned(),
            String::new(),
            "s2".to_owned(),
            "s3".to_owned(),
            "s4".to_owned(),
            "s5".to_owned(),
            "s6".to_owned(),
        ],
        presence_penalty: Some(-5.0),
        frequency_penalty: Some(5.0),
        seed: Some(42),
        media_resolution: Some(GeminiMediaResolution::High),
    };
    let resolved = features.resolve(WebSearchMode::Tool, Some(&caller));
    let opts = &resolved.request.options;
    assert_eq!(opts.stream, None, "explicit None overrides default_value");
    assert_eq!(opts.store, Some(true));
    assert_eq!(
        opts.thinking_level, None,
        "unsupported minimal level stripped"
    );
    assert_eq!(
        opts.thinking_budget,
        Some(32_768),
        "budget active and clamped when thinking_level omitted"
    );
    assert_eq!(opts.include_thoughts, Some(false));
    assert_eq!(opts.service_tier, Some(GeminiServiceTier::Flex));
    assert_eq!(opts.max_output_tokens, Some(65_536));
    assert_eq!(
        opts.function_calling_mode,
        Some(GeminiFunctionCallingMode::AnyFirstStep)
    );
    assert!(!opts.google_search, "Tool mode suppresses built-in search");
    assert!(!opts.url_context, "Tool mode suppresses built-in fetch");
    assert!(!resolved.builtin_web_search);
    assert!(!resolved.builtin_web_fetch);
    assert_eq!(opts.temperature, Some(2.0));
    assert_eq!(opts.top_p, Some(0.0));
    assert_eq!(opts.top_k, Some(64));
    assert_eq!(opts.stop_sequences, ["s1", "s2", "s3", "s4", "s5"]);
    assert_eq!(opts.presence_penalty, Some(-2.0));
    assert_eq!(opts.frequency_penalty, Some(2.0));
    assert_eq!(opts.seed, Some(42));
    assert_eq!(opts.media_resolution, Some(GeminiMediaResolution::High));
}

#[test]
fn zero_thinking_budget_marks_thinking_disabled_and_wire_strings_match_spec() {
    let legacy = GeminiFeatures {
        thinking_budget: Some(GeminiThinkingBudgetFeature {
            min: -1,
            max: 24_576,
            default_value: Some(-1),
        }),
        ..Default::default()
    };
    let active = legacy.resolve(WebSearchMode::Off, None);
    assert!(active.thinking_enabled);
    assert_eq!(active.request.options.thinking_budget, Some(-1));

    let off = legacy.resolve(
        WebSearchMode::Off,
        Some(&GeminiOptions {
            thinking_budget: Some(0),
            ..Default::default()
        }),
    );
    assert!(!off.thinking_enabled);
    assert_eq!(off.request.options.thinking_budget, Some(0));

    assert_eq!(
        [
            GeminiThinkingLevel::Minimal,
            GeminiThinkingLevel::Low,
            GeminiThinkingLevel::Medium,
            GeminiThinkingLevel::High,
            GeminiThinkingLevel::Xhigh,
        ]
        .map(GeminiThinkingLevel::as_str),
        ["MINIMAL", "LOW", "MEDIUM", "HIGH", "XHIGH"]
    );
    assert_eq!(GeminiServiceTier::Standard.as_str(), "standard");
    assert_eq!(GeminiServiceTier::Flex.as_str(), "flex");
    assert_eq!(GeminiServiceTier::Priority.as_str(), "priority");
    assert_eq!(
        GeminiMediaResolution::Medium.as_str(),
        "MEDIA_RESOLUTION_MEDIUM"
    );
    assert_eq!(
        [
            GeminiFunctionCallingMode::Auto,
            GeminiFunctionCallingMode::None,
            GeminiFunctionCallingMode::Any,
            GeminiFunctionCallingMode::Validated,
            GeminiFunctionCallingMode::AnyFirstStep,
        ]
        .map(|mode| mode.wire_mode_for_step(0)),
        [
            Some("AUTO"),
            Some("NONE"),
            Some("ANY"),
            Some("VALIDATED"),
            Some("ANY")
        ]
    );
    assert_eq!(
        GeminiFunctionCallingMode::AnyFirstStep.wire_mode_for_step(1),
        None
    );
}

#[test]
fn unset_upper_bounds_pass_values_through_and_unusable_values_are_dropped() {
    let features = GeminiFeatures {
        max_output_tokens: Some(GeminiTokenLimitFeature {
            max: 0,
            default_value: None,
        }),
        thinking_budget: Some(GeminiThinkingBudgetFeature {
            min: 128,
            max: 0,
            default_value: None,
        }),
        temperature: Some(GeminiFloatRangeFeature {
            min: 0.0,
            max: 2.0,
            default_value: None,
        }),
        top_p: Some(GeminiFloatRangeFeature {
            min: 0.5,
            max: 0.0,
            default_value: None,
        }),
        top_k: Some(GeminiIntRangeFeature {
            min: 1,
            max: 0,
            default_value: None,
        }),
        stop_sequences: Some(GeminiStopSequencesFeature { max_sequences: 0 }),
        ..Default::default()
    };
    let caller = GeminiOptions {
        max_output_tokens: Some(0),
        thinking_budget: Some(64),
        temperature: Some(f64::NAN),
        top_p: Some(3.0),
        top_k: Some(500),
        stop_sequences: ["s1", "s2", "s3", "s4", "s5", "s6"]
            .map(str::to_owned)
            .to_vec(),
        ..Default::default()
    };
    let opts = features
        .resolve(WebSearchMode::Off, Some(&caller))
        .request
        .options;
    assert_eq!(
        opts.max_output_tokens, None,
        "a zero token limit is dropped"
    );
    assert_eq!(opts.thinking_budget, Some(64));
    assert_eq!(opts.temperature, None, "a non-finite value is dropped");
    assert_eq!(opts.top_p, Some(3.0));
    assert_eq!(opts.top_k, Some(500));
    assert_eq!(
        opts.stop_sequences,
        ["s1", "s2", "s3", "s4", "s5"],
        "an unset sequence limit allows five"
    );
}
