//! Layer-1 capability intersection, clamping, and wire-string tests for Anthropic Messages.

use lemma_model::{
    AnthropicBoolFeature, AnthropicCacheControl, AnthropicCacheControlFeature, AnthropicCacheTtl,
    AnthropicEffort, AnthropicEffortFeature, AnthropicFeatures, AnthropicFloatRangeFeature,
    AnthropicIntRangeFeature, AnthropicOptions, AnthropicServiceTier, AnthropicServiceTierFeature,
    AnthropicSpeed, AnthropicSpeedFeature, AnthropicStopSequencesFeature, AnthropicThinkingDisplay,
    AnthropicThinkingDisplayFeature, AnthropicThinkingFeature, AnthropicThinkingType,
    AnthropicTokenLimitFeature, AnthropicToolChoice, AnthropicToolChoiceFeature,
    AnthropicWebSearchFeature, AnthropicWebSearchOptions, WebSearchMode,
};

fn full_features() -> AnthropicFeatures {
    AnthropicFeatures {
        tools: true,
        image_input: true,
        file_input: true,
        deepseek_web_search: false,
        stream: Some(AnthropicBoolFeature {
            default_value: Some(true),
        }),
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
            default_value: Some(AnthropicEffort::High),
        }),
        thinking: Some(AnthropicThinkingFeature {
            types: vec![
                AnthropicThinkingType::Adaptive,
                AnthropicThinkingType::Enabled,
                AnthropicThinkingType::Disabled,
                AnthropicThinkingType::BetweenTools,
            ],
            default_type: Some(AnthropicThinkingType::Adaptive),
        }),
        thinking_display: Some(AnthropicThinkingDisplayFeature {
            values: vec![
                AnthropicThinkingDisplay::Summarized,
                AnthropicThinkingDisplay::Omitted,
            ],
            default_value: Some(AnthropicThinkingDisplay::Summarized),
        }),
        thinking_budget_tokens: Some(AnthropicIntRangeFeature {
            min: 1024,
            max: 64_000,
            default_value: Some(16_384),
        }),
        web_search: Some(AnthropicWebSearchFeature {
            max_uses_limit: Some(10),
            default_max_uses: Some(5),
        }),
        cache_control: Some(AnthropicCacheControlFeature {
            ttls: vec![AnthropicCacheTtl::M5, AnthropicCacheTtl::H1],
            default_value: Some(AnthropicCacheControl { ttl: None }),
        }),
        tool_choice: Some(AnthropicToolChoiceFeature {
            values: vec![
                AnthropicToolChoice::Auto,
                AnthropicToolChoice::None,
                AnthropicToolChoice::Any,
                AnthropicToolChoice::AnyFirstStep,
            ],
            default_value: None,
        }),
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
        speed: Some(AnthropicSpeedFeature {
            values: vec![AnthropicSpeed::Standard, AnthropicSpeed::Fast],
            default_value: None,
        }),
        stop_sequences: Some(AnthropicStopSequencesFeature { max_sequences: 2 }),
        temperature: Some(AnthropicFloatRangeFeature {
            min: 0.0,
            max: 1.0,
            default_value: None,
        }),
        top_p: Some(AnthropicFloatRangeFeature {
            min: 0.0,
            max: 1.0,
            default_value: None,
        }),
        top_k: Some(AnthropicIntRangeFeature {
            min: 1,
            max: 100,
            default_value: None,
        }),
    }
}

#[test]
fn defaults_apply_when_caller_options_are_absent() {
    let features = full_features();
    let resolved = features.resolve(WebSearchMode::Builtin, None);
    assert!(resolved.tool_calling);
    assert!(resolved.thinking_enabled);
    assert!(resolved.builtin_web_search);
    assert_eq!(resolved.request.options.stream, Some(true));
    assert_eq!(resolved.request.options.max_tokens, Some(128_000));
    assert_eq!(resolved.request.options.effort, Some(AnthropicEffort::High));
    assert_eq!(
        resolved.request.options.thinking,
        Some(AnthropicThinkingType::Adaptive)
    );
    assert_eq!(
        resolved.request.options.thinking_display,
        Some(AnthropicThinkingDisplay::Summarized)
    );
    assert_eq!(resolved.request.options.thinking_budget_tokens, None);
    assert_eq!(
        resolved.request.options.web_search,
        Some(AnthropicWebSearchOptions { max_uses: Some(5) })
    );
    assert_eq!(
        resolved.request.options.cache_control,
        Some(AnthropicCacheControl { ttl: None })
    );
}

#[test]
fn explicit_options_clamp_strip_and_handle_thinking_modes() {
    let mut features = full_features();
    features.effort = Some(AnthropicEffortFeature {
        values: vec![AnthropicEffort::Low, AnthropicEffort::Medium],
        default_value: None,
    });
    features.cache_control = Some(AnthropicCacheControlFeature {
        ttls: vec![AnthropicCacheTtl::M5],
        default_value: None,
    });

    let manual = AnthropicOptions {
        stream: None,
        max_tokens: Some(999_999),
        effort: Some(AnthropicEffort::Max),
        thinking: Some(AnthropicThinkingType::Enabled),
        thinking_display: Some(AnthropicThinkingDisplay::Omitted),
        thinking_budget_tokens: Some(512),
        web_search: Some(AnthropicWebSearchOptions { max_uses: Some(50) }),
        deepseek_web_search: true,
        cache_control: Some(AnthropicCacheControl {
            ttl: Some(AnthropicCacheTtl::H1),
        }),
        tool_choice: Some(AnthropicToolChoice::AnyFirstStep),
        disable_parallel_tool_use: Some(true),
        service_tier: Some(AnthropicServiceTier::StandardOnly),
        speed: Some(AnthropicSpeed::Fast),
        stop_sequences: vec![
            "END".to_owned(),
            String::new(),
            "STOP".to_owned(),
            "EXTRA".to_owned(),
        ],
        temperature: Some(1.8),
        top_p: Some(-0.5),
        top_k: Some(500),
    };
    let resolved = features.resolve(WebSearchMode::Unspecified, Some(&manual));
    assert!(resolved.thinking_enabled);
    assert!(resolved.builtin_web_search);
    assert_eq!(resolved.request.options.stream, None);
    assert_eq!(resolved.request.options.max_tokens, Some(128_000));
    assert_eq!(resolved.request.options.effort, None);
    assert_eq!(
        resolved.request.options.thinking,
        Some(AnthropicThinkingType::Enabled)
    );
    assert_eq!(
        resolved.request.options.thinking_display,
        Some(AnthropicThinkingDisplay::Omitted)
    );
    assert_eq!(resolved.request.options.thinking_budget_tokens, Some(1024));
    assert_eq!(
        resolved.request.options.web_search,
        Some(AnthropicWebSearchOptions { max_uses: Some(10) })
    );
    assert!(!resolved.request.options.deepseek_web_search);
    assert_eq!(
        resolved.request.options.cache_control,
        Some(AnthropicCacheControl { ttl: None })
    );
    assert_eq!(
        resolved.request.options.stop_sequences,
        vec!["END".to_owned(), "STOP".to_owned()]
    );
    assert_eq!(resolved.request.options.temperature, Some(1.0));
    assert_eq!(resolved.request.options.top_p, Some(0.0));
    assert_eq!(resolved.request.options.top_k, Some(100));

    let disabled = AnthropicOptions {
        thinking: Some(AnthropicThinkingType::Disabled),
        thinking_display: Some(AnthropicThinkingDisplay::Summarized),
        thinking_budget_tokens: Some(4096),
        ..Default::default()
    };
    let resolved_disabled = features.resolve(WebSearchMode::Off, Some(&disabled));
    assert!(!resolved_disabled.thinking_enabled);
    assert!(!resolved_disabled.builtin_web_search);
    assert_eq!(resolved_disabled.request.options.thinking_display, None);
    assert_eq!(
        resolved_disabled.request.options.thinking_budget_tokens,
        None
    );

    let between = AnthropicOptions {
        thinking: Some(AnthropicThinkingType::BetweenTools),
        thinking_display: Some(AnthropicThinkingDisplay::Summarized),
        ..Default::default()
    };
    let resolved_between = features.resolve(WebSearchMode::Tool, Some(&between));
    assert!(resolved_between.thinking_enabled);
    assert_eq!(resolved_between.request.options.thinking_display, None);
}

#[test]
fn deepseek_web_search_and_wire_strings_match_spec() {
    let deepseek = AnthropicFeatures {
        tools: true,
        deepseek_web_search: true,
        ..Default::default()
    };
    let resolved = deepseek.resolve(WebSearchMode::Builtin, None);
    assert!(resolved.builtin_web_search);
    assert!(resolved.request.options.deepseek_web_search);
    assert_eq!(resolved.request.options.web_search, None);

    assert_eq!(AnthropicEffort::Low.as_str(), "low");
    assert_eq!(AnthropicEffort::Medium.as_str(), "medium");
    assert_eq!(AnthropicEffort::High.as_str(), "high");
    assert_eq!(AnthropicEffort::Xhigh.as_str(), "xhigh");
    assert_eq!(AnthropicEffort::Max.as_str(), "max");
    assert_eq!(AnthropicThinkingType::Adaptive.as_str(), "adaptive");
    assert_eq!(AnthropicThinkingType::Enabled.as_str(), "enabled");
    assert_eq!(AnthropicThinkingType::Disabled.as_str(), "disabled");
    assert_eq!(
        AnthropicThinkingType::BetweenTools.as_str(),
        "between_tools"
    );
    assert_eq!(AnthropicThinkingDisplay::Summarized.as_str(), "summarized");
    assert_eq!(AnthropicThinkingDisplay::Omitted.as_str(), "omitted");
    assert_eq!(AnthropicCacheTtl::M5.as_str(), "5m");
    assert_eq!(AnthropicCacheTtl::H1.as_str(), "1h");
    assert_eq!(AnthropicServiceTier::Auto.as_str(), "auto");
    assert_eq!(AnthropicServiceTier::StandardOnly.as_str(), "standard_only");
    assert_eq!(AnthropicSpeed::Standard.as_str(), "standard");
    assert_eq!(AnthropicSpeed::Fast.as_str(), "fast");
    assert_eq!(
        AnthropicToolChoice::Auto.wire_type_for_step(0),
        Some("auto")
    );
    assert_eq!(
        AnthropicToolChoice::None.wire_type_for_step(1),
        Some("none")
    );
    assert_eq!(AnthropicToolChoice::Any.wire_type_for_step(2), Some("any"));
    assert_eq!(
        AnthropicToolChoice::AnyFirstStep.wire_type_for_step(0),
        Some("any")
    );
    assert_eq!(
        AnthropicToolChoice::AnyFirstStep.wire_type_for_step(1),
        None
    );
}

#[test]
fn unset_upper_bounds_only_enforce_minimums() {
    let features = AnthropicFeatures {
        max_tokens: Some(AnthropicTokenLimitFeature {
            max: 0,
            default_value: None,
        }),
        web_search: Some(AnthropicWebSearchFeature {
            max_uses_limit: None,
            default_max_uses: None,
        }),
        temperature: Some(AnthropicFloatRangeFeature {
            min: 0.5,
            max: 0.0,
            default_value: None,
        }),
        top_k: Some(AnthropicIntRangeFeature {
            min: 1,
            max: 0,
            default_value: None,
        }),
        stop_sequences: Some(AnthropicStopSequencesFeature { max_sequences: 0 }),
        ..Default::default()
    };
    let caller = AnthropicOptions {
        max_tokens: Some(0),
        web_search: Some(AnthropicWebSearchOptions { max_uses: Some(0) }),
        temperature: Some(3.0),
        top_k: Some(0),
        stop_sequences: ["s1", "s2", "s3", "s4", "s5"].map(str::to_owned).to_vec(),
        ..Default::default()
    };
    let opts = features
        .resolve(WebSearchMode::Unspecified, Some(&caller))
        .request
        .options;
    assert_eq!(opts.max_tokens, Some(1));
    assert_eq!(
        opts.web_search,
        Some(AnthropicWebSearchOptions { max_uses: Some(1) })
    );
    assert_eq!(opts.temperature, Some(3.0));
    assert_eq!(opts.top_k, Some(1));
    assert_eq!(
        opts.stop_sequences,
        ["s1", "s2", "s3", "s4"],
        "an unset sequence limit allows four"
    );
}
