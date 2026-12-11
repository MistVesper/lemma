//! Layer-1 `OpenaiChatFeatures` resolution and wire enum representations.

use lemma_model::{
    OpenaiBoolFeature, OpenaiChatFeatures, OpenaiChatOptions, OpenaiFloatRangeFeature,
    OpenaiIntRangeFeature, OpenaiPromptCacheMode, OpenaiPromptCacheOptions,
    OpenaiPromptCacheOptionsFeature, OpenaiPromptCacheRetention, OpenaiPromptCacheRetentionFeature,
    OpenaiPromptCacheTtl, OpenaiReasoningEffort, OpenaiReasoningEffortFeature,
    OpenaiSearchContextSize, OpenaiServiceTier, OpenaiServiceTierFeature, OpenaiStopFeature,
    OpenaiThinkingFeature, OpenaiThinkingType, OpenaiTokenLimitFeature, OpenaiToolChoice,
    OpenaiToolChoiceFeature, OpenaiVerbosity, OpenaiVerbosityFeature, OpenaiWebSearchOptions,
    OpenaiWebSearchOptionsFeature, WebSearchMode,
};

#[test]
fn wire_enum_strings_match_openai_chat_completions_reference() {
    assert_eq!(
        [
            OpenaiReasoningEffort::None.as_str(),
            OpenaiReasoningEffort::Minimal.as_str(),
            OpenaiReasoningEffort::Low.as_str(),
            OpenaiReasoningEffort::Medium.as_str(),
            OpenaiReasoningEffort::High.as_str(),
            OpenaiReasoningEffort::Xhigh.as_str(),
            OpenaiReasoningEffort::Max.as_str(),
        ],
        ["none", "minimal", "low", "medium", "high", "xhigh", "max"]
    );
    assert_eq!(
        [
            OpenaiThinkingType::Enabled.as_str(),
            OpenaiThinkingType::Disabled.as_str(),
        ],
        ["enabled", "disabled"]
    );
    assert_eq!(
        [
            OpenaiServiceTier::Auto.as_str(),
            OpenaiServiceTier::Default.as_str(),
            OpenaiServiceTier::Flex.as_str(),
            OpenaiServiceTier::Scale.as_str(),
            OpenaiServiceTier::Priority.as_str(),
            OpenaiServiceTier::Fast.as_str(),
        ],
        ["auto", "default", "flex", "scale", "priority", "fast"]
    );
    assert_eq!(
        [
            OpenaiSearchContextSize::Low.as_str(),
            OpenaiSearchContextSize::Medium.as_str(),
            OpenaiSearchContextSize::High.as_str(),
        ],
        ["low", "medium", "high"]
    );
    assert_eq!(
        [
            OpenaiVerbosity::Low.as_str(),
            OpenaiVerbosity::Medium.as_str(),
            OpenaiVerbosity::High.as_str(),
        ],
        ["low", "medium", "high"]
    );
    assert_eq!(
        [
            OpenaiPromptCacheMode::Implicit.as_str(),
            OpenaiPromptCacheMode::Explicit.as_str(),
            OpenaiPromptCacheTtl::M30.as_str(),
            OpenaiPromptCacheRetention::InMemory.as_str(),
            OpenaiPromptCacheRetention::H24.as_str(),
        ],
        ["implicit", "explicit", "30m", "in_memory", "24h"]
    );
    assert_eq!(
        [
            OpenaiToolChoice::Auto.wire_str(0),
            OpenaiToolChoice::None.wire_str(0),
            OpenaiToolChoice::Required.wire_str(1),
            OpenaiToolChoice::RequiredFirstStep.wire_str(0),
            OpenaiToolChoice::RequiredFirstStep.wire_str(1),
        ],
        [
            Some("auto"),
            Some("none"),
            Some("required"),
            Some("required"),
            None,
        ]
    );
}

#[test]
fn resolve_intersects_subsets_clamps_ranges_and_strips_unmounted_features() {
    let features = OpenaiChatFeatures {
        tools: true,
        developer_role: true,
        stream_include_usage: true,
        prompt_cache_key: true,
        reasoning_effort: Some(OpenaiReasoningEffortFeature {
            values: vec![OpenaiReasoningEffort::Low, OpenaiReasoningEffort::High],
            default_value: Some(OpenaiReasoningEffort::Low),
        }),
        service_tier: Some(OpenaiServiceTierFeature {
            values: vec![OpenaiServiceTier::Flex],
            default_value: None,
        }),
        max_completion_tokens: Some(OpenaiTokenLimitFeature {
            max: 4096,
            default_value: None,
        }),
        max_tokens: Some(OpenaiTokenLimitFeature {
            max: 0,
            default_value: None,
        }),
        verbosity: Some(OpenaiVerbosityFeature {
            values: vec![OpenaiVerbosity::Low],
            default_value: None,
        }),
        prompt_cache_options: Some(OpenaiPromptCacheOptionsFeature {
            ttls: vec![OpenaiPromptCacheTtl::M30],
            default_value: None,
        }),
        prompt_cache_retention: Some(OpenaiPromptCacheRetentionFeature {
            values: vec![OpenaiPromptCacheRetention::H24],
            default_value: None,
        }),
        temperature: Some(OpenaiFloatRangeFeature {
            min: 0.0,
            max: 2.0,
            default_value: None,
        }),
        top_p: Some(OpenaiFloatRangeFeature {
            min: 0.0,
            max: 1.0,
            default_value: None,
        }),
        top_k: Some(OpenaiIntRangeFeature {
            min: 1,
            max: 50,
            default_value: None,
        }),
        frequency_penalty: Some(OpenaiFloatRangeFeature {
            min: -2.0,
            max: 2.0,
            default_value: None,
        }),
        presence_penalty: Some(OpenaiFloatRangeFeature {
            min: -2.0,
            max: 2.0,
            default_value: None,
        }),
        parallel_tool_calls: Some(OpenaiBoolFeature {
            default_value: None,
        }),
        stop: Some(OpenaiStopFeature { max_sequences: 0 }),
        stream: Some(OpenaiBoolFeature {
            default_value: Some(true),
        }),
        store: Some(OpenaiBoolFeature {
            default_value: Some(false),
        }),
        tool_choice: Some(OpenaiToolChoiceFeature {
            values: vec![
                OpenaiToolChoice::Auto,
                OpenaiToolChoice::None,
                OpenaiToolChoice::RequiredFirstStep,
            ],
            default_value: None,
        }),
        ..Default::default()
    };

    let raw = OpenaiChatOptions {
        reasoning_effort: Some(OpenaiReasoningEffort::Max),
        thinking: Some(OpenaiThinkingType::Enabled),
        enable_thinking: Some(true),
        service_tier: Some(OpenaiServiceTier::Flex),
        web_search_options: Some(OpenaiWebSearchOptions {
            search_context_size: Some(OpenaiSearchContextSize::High),
        }),
        deepseek_web_search: true,
        glm_web_search: true,
        max_completion_tokens: Some(99_999),
        max_tokens: Some(1024),
        verbosity: Some(OpenaiVerbosity::High),
        prompt_cache_options: Some(OpenaiPromptCacheOptions {
            mode: Some(OpenaiPromptCacheMode::Explicit),
            ttl: Some(OpenaiPromptCacheTtl::M30),
        }),
        prompt_cache_retention: Some(OpenaiPromptCacheRetention::InMemory),
        temperature: Some(4.5),
        top_p: Some(f64::NAN),
        top_k: Some(999),
        frequency_penalty: Some(-5.0),
        presence_penalty: Some(1.5),
        parallel_tool_calls: Some(false),
        stop: vec![
            "s1".to_owned(),
            String::new(),
            "s2".to_owned(),
            "s3".to_owned(),
            "s4".to_owned(),
            "s5".to_owned(),
        ],
        stream: Some(false),
        store: None,
        tool_choice: Some(OpenaiToolChoice::Required),
    };

    let defaulted = features.resolve(WebSearchMode::Unspecified, None);
    assert_eq!(defaulted.request.options.stream, Some(true));
    assert_eq!(defaulted.request.options.store, Some(false));
    assert_eq!(
        defaulted.request.options.reasoning_effort,
        Some(OpenaiReasoningEffort::Low)
    );

    let resolved = features.resolve(WebSearchMode::Unspecified, Some(&raw));
    assert!(resolved.tool_calling);
    assert!(resolved.thinking_enabled);
    assert!(!resolved.builtin_web_search);
    assert!(resolved.request.developer_role);
    assert!(resolved.request.stream_include_usage);
    assert!(resolved.request.prompt_cache_key);

    let out = &resolved.request.options;
    assert_eq!(out.reasoning_effort, None, "disallowed effort stripped");
    assert_eq!(out.thinking, None, "unmounted thinking stripped");
    assert_eq!(
        out.enable_thinking, None,
        "unmounted enable_thinking stripped"
    );
    assert_eq!(out.service_tier, Some(OpenaiServiceTier::Flex));
    assert_eq!(out.max_completion_tokens, Some(4096));
    assert_eq!(out.max_tokens, Some(1024));
    assert_eq!(out.verbosity, None, "disallowed verbosity stripped");
    assert_eq!(
        out.prompt_cache_options,
        Some(OpenaiPromptCacheOptions {
            mode: Some(OpenaiPromptCacheMode::Explicit),
            ttl: Some(OpenaiPromptCacheTtl::M30),
        })
    );
    assert_eq!(out.prompt_cache_retention, None);
    assert_eq!(out.temperature, Some(2.0));
    assert_eq!(out.top_p, None, "NaN float rejected");
    assert_eq!(out.top_k, Some(50));
    assert_eq!(out.frequency_penalty, Some(-2.0));
    assert_eq!(out.presence_penalty, Some(1.5));
    assert_eq!(out.parallel_tool_calls, Some(false));
    assert_eq!(out.stop, ["s1", "s2", "s3", "s4"]);
    assert_eq!(out.stream, Some(false));
    assert_eq!(out.store, None, "explicit None omits store despite default");
    assert_eq!(out.tool_choice, None, "disallowed Required stripped");
}

#[test]
fn resolve_activates_mounted_web_search_and_disables_thinking_when_turned_off() {
    let openai_ws = OpenaiChatFeatures {
        web_search_options: Some(OpenaiWebSearchOptionsFeature {
            context_sizes: vec![OpenaiSearchContextSize::Medium],
            default_context_size: Some(OpenaiSearchContextSize::Medium),
        }),
        thinking: Some(OpenaiThinkingFeature {
            types: vec![OpenaiThinkingType::Enabled, OpenaiThinkingType::Disabled],
            default_type: None,
        }),
        stop: Some(OpenaiStopFeature { max_sequences: 2 }),
        ..Default::default()
    };
    let active = openai_ws.resolve(
        WebSearchMode::Builtin,
        Some(&OpenaiChatOptions {
            thinking: Some(OpenaiThinkingType::Disabled),
            stop: vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
            ..Default::default()
        }),
    );
    assert!(!active.thinking_enabled);
    assert!(active.builtin_web_search);
    assert_eq!(
        active.request.options.web_search_options,
        Some(OpenaiWebSearchOptions {
            search_context_size: Some(OpenaiSearchContextSize::Medium),
        })
    );
    assert_eq!(active.request.options.stop, ["a", "b"]);

    let suppressed = openai_ws.resolve(
        WebSearchMode::Tool,
        Some(&OpenaiChatOptions {
            web_search_options: Some(OpenaiWebSearchOptions {
                search_context_size: Some(OpenaiSearchContextSize::Medium),
            }),
            ..Default::default()
        }),
    );
    assert!(!suppressed.builtin_web_search);
    assert_eq!(suppressed.request.options.web_search_options, None);

    let ds = OpenaiChatFeatures {
        deepseek_web_search: true,
        ..Default::default()
    };
    assert!(
        ds.resolve(WebSearchMode::Builtin, None)
            .request
            .options
            .deepseek_web_search
    );

    let glm = OpenaiChatFeatures {
        glm_web_search: true,
        ..Default::default()
    };
    assert!(
        glm.resolve(WebSearchMode::Builtin, None)
            .request
            .options
            .glm_web_search
    );

    let without_builtin = OpenaiChatFeatures::default().resolve(WebSearchMode::Builtin, None);
    assert!(!without_builtin.builtin_web_search);
    assert_eq!(without_builtin.request.options.web_search_options, None);
}

#[test]
fn resolve_without_session_options_applies_the_default_thinking_type() {
    let features = OpenaiChatFeatures {
        thinking: Some(OpenaiThinkingFeature {
            types: vec![OpenaiThinkingType::Enabled, OpenaiThinkingType::Disabled],
            default_type: Some(OpenaiThinkingType::Disabled),
        }),
        ..Default::default()
    };

    let resolved = features.resolve(WebSearchMode::Unspecified, None);

    assert_eq!(
        resolved.request.options.thinking,
        Some(OpenaiThinkingType::Disabled)
    );
    assert!(!resolved.thinking_enabled);
}
