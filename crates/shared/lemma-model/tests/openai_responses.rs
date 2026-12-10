//! Layer-1 `OpenaiResponsesFeatures` resolution and wire enum representations.

use lemma_model::{
    OpenaiBoolFeature, OpenaiFloatRangeFeature, OpenaiPromptCacheMode, OpenaiPromptCacheRetention,
    OpenaiPromptCacheRetentionFeature, OpenaiReasoningContext, OpenaiReasoningContextFeature,
    OpenaiReasoningEffort, OpenaiReasoningEffortFeature, OpenaiReasoningMode,
    OpenaiReasoningModeFeature, OpenaiReasoningSummary, OpenaiReasoningSummaryFeature,
    OpenaiResponsesFeatures, OpenaiResponsesOptions, OpenaiResponsesPromptCacheOptions,
    OpenaiResponsesPromptCacheOptionsFeature, OpenaiResponsesPromptCacheTtl,
    OpenaiResponsesServiceTier, OpenaiResponsesServiceTierFeature, OpenaiSearchContextSize,
    OpenaiTokenLimitFeature, OpenaiToolChoice, OpenaiToolChoiceFeature, OpenaiVerbosity,
    OpenaiVerbosityFeature, OpenaiWebSearchOptions, OpenaiWebSearchOptionsFeature, WebSearchMode,
};

#[test]
fn wire_enum_strings_match_openai_responses_reference() {
    assert_eq!(
        [
            OpenaiReasoningSummary::Auto.as_str(),
            OpenaiReasoningSummary::Concise.as_str(),
            OpenaiReasoningSummary::Detailed.as_str(),
        ],
        ["auto", "concise", "detailed"]
    );
    assert_eq!(
        [
            OpenaiReasoningContext::Auto.as_str(),
            OpenaiReasoningContext::CurrentTurn.as_str(),
            OpenaiReasoningContext::AllTurns.as_str(),
        ],
        ["auto", "current_turn", "all_turns"]
    );
    assert_eq!(
        [
            OpenaiReasoningMode::Standard.as_str(),
            OpenaiReasoningMode::Pro.as_str(),
        ],
        ["standard", "pro"]
    );
    assert_eq!(
        [
            OpenaiResponsesServiceTier::Auto.as_str(),
            OpenaiResponsesServiceTier::Default.as_str(),
            OpenaiResponsesServiceTier::Flex.as_str(),
            OpenaiResponsesServiceTier::Scale.as_str(),
            OpenaiResponsesServiceTier::Priority.as_str(),
            OpenaiResponsesServiceTier::Fast.as_str(),
            OpenaiResponsesServiceTier::Ultrafast.as_str(),
        ],
        [
            "auto",
            "default",
            "flex",
            "scale",
            "priority",
            "fast",
            "ultrafast",
        ]
    );
    assert_eq!(
        [
            OpenaiResponsesPromptCacheTtl::M30.as_str(),
            OpenaiResponsesPromptCacheTtl::H12.as_str(),
        ],
        ["30m", "12h"]
    );
}

#[test]
fn resolve_applies_defaults_intersects_subsets_and_handles_web_search_modes() {
    let features = OpenaiResponsesFeatures {
        tools: true,
        encrypted_reasoning: true,
        prompt_cache_key: true,
        image_input: true,
        file_input: true,
        stream: Some(OpenaiBoolFeature {
            default_value: Some(true),
        }),
        store: Some(OpenaiBoolFeature {
            default_value: Some(false),
        }),
        reasoning_effort: Some(OpenaiReasoningEffortFeature {
            values: vec![
                OpenaiReasoningEffort::None,
                OpenaiReasoningEffort::Medium,
                OpenaiReasoningEffort::High,
            ],
            default_value: Some(OpenaiReasoningEffort::Medium),
        }),
        reasoning_summary: Some(OpenaiReasoningSummaryFeature {
            values: vec![
                OpenaiReasoningSummary::Auto,
                OpenaiReasoningSummary::Detailed,
            ],
            default_value: Some(OpenaiReasoningSummary::Auto),
        }),
        reasoning_context: Some(OpenaiReasoningContextFeature {
            values: vec![OpenaiReasoningContext::AllTurns],
            default_value: None,
        }),
        reasoning_mode: Some(OpenaiReasoningModeFeature {
            values: vec![OpenaiReasoningMode::Standard, OpenaiReasoningMode::Pro],
            default_value: None,
        }),
        service_tier: Some(OpenaiResponsesServiceTierFeature {
            values: vec![OpenaiResponsesServiceTier::Ultrafast],
            default_value: None,
        }),
        web_search: Some(OpenaiWebSearchOptionsFeature {
            context_sizes: vec![
                OpenaiSearchContextSize::Medium,
                OpenaiSearchContextSize::High,
            ],
            default_context_size: Some(OpenaiSearchContextSize::Medium),
        }),
        tool_choice: Some(OpenaiToolChoiceFeature {
            values: vec![
                OpenaiToolChoice::Auto,
                OpenaiToolChoice::None,
                OpenaiToolChoice::RequiredFirstStep,
            ],
            default_value: None,
        }),
        max_output_tokens: Some(OpenaiTokenLimitFeature {
            max: 16_384,
            default_value: None,
        }),
        max_tool_calls: Some(OpenaiTokenLimitFeature {
            max: 8,
            default_value: None,
        }),
        text_verbosity: Some(OpenaiVerbosityFeature {
            values: vec![OpenaiVerbosity::Low, OpenaiVerbosity::Medium],
            default_value: None,
        }),
        prompt_cache_options: Some(OpenaiResponsesPromptCacheOptionsFeature {
            ttls: vec![
                OpenaiResponsesPromptCacheTtl::M30,
                OpenaiResponsesPromptCacheTtl::H12,
            ],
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
        parallel_tool_calls: Some(OpenaiBoolFeature {
            default_value: None,
        }),
    };

    let defaults = features.resolve(WebSearchMode::Builtin, None);
    assert!(defaults.tool_calling);
    assert!(defaults.thinking_enabled);
    assert!(defaults.builtin_web_search);
    assert!(defaults.request.encrypted_reasoning);
    assert!(defaults.request.prompt_cache_key);
    assert_eq!(defaults.request.options.stream, Some(true));
    assert_eq!(defaults.request.options.store, Some(false));
    assert_eq!(
        defaults.request.options.reasoning_effort,
        Some(OpenaiReasoningEffort::Medium)
    );
    assert_eq!(
        defaults.request.options.reasoning_summary,
        Some(OpenaiReasoningSummary::Auto)
    );
    assert_eq!(
        defaults.request.options.web_search,
        Some(OpenaiWebSearchOptions {
            search_context_size: Some(OpenaiSearchContextSize::Medium),
        })
    );

    let custom = features.resolve(
        WebSearchMode::Tool,
        Some(&OpenaiResponsesOptions {
            stream: Some(false),
            store: None,
            reasoning_effort: Some(OpenaiReasoningEffort::None),
            reasoning_summary: Some(OpenaiReasoningSummary::Concise),
            reasoning_context: Some(OpenaiReasoningContext::AllTurns),
            reasoning_mode: Some(OpenaiReasoningMode::Pro),
            service_tier: Some(OpenaiResponsesServiceTier::Ultrafast),
            web_search: Some(OpenaiWebSearchOptions {
                search_context_size: Some(OpenaiSearchContextSize::High),
            }),
            tool_choice: Some(OpenaiToolChoice::RequiredFirstStep),
            max_output_tokens: Some(99_999),
            max_tool_calls: Some(20),
            text_verbosity: Some(OpenaiVerbosity::High),
            prompt_cache_options: Some(OpenaiResponsesPromptCacheOptions {
                mode: Some(OpenaiPromptCacheMode::Explicit),
                ttl: Some(OpenaiResponsesPromptCacheTtl::H12),
            }),
            prompt_cache_retention: Some(OpenaiPromptCacheRetention::InMemory),
            temperature: Some(2.5),
            top_p: Some(0.8),
            parallel_tool_calls: Some(true),
        }),
    );
    assert!(
        !custom.thinking_enabled,
        "effort=none disables thinking replay"
    );
    assert!(
        !custom.builtin_web_search,
        "WebSearchMode::Tool suppresses built-in search"
    );
    let out = &custom.request.options;
    assert_eq!(out.stream, Some(false));
    assert_eq!(out.store, None);
    assert_eq!(out.reasoning_summary, None, "disallowed Concise stripped");
    assert_eq!(
        out.reasoning_context,
        Some(OpenaiReasoningContext::AllTurns)
    );
    assert_eq!(out.reasoning_mode, Some(OpenaiReasoningMode::Pro));
    assert_eq!(
        out.service_tier,
        Some(OpenaiResponsesServiceTier::Ultrafast)
    );
    assert_eq!(out.web_search, None);
    assert_eq!(out.tool_choice, Some(OpenaiToolChoice::RequiredFirstStep));
    assert_eq!(out.max_output_tokens, Some(16_384));
    assert_eq!(out.max_tool_calls, Some(8));
    assert_eq!(out.text_verbosity, None);
    assert_eq!(
        out.prompt_cache_options,
        Some(OpenaiResponsesPromptCacheOptions {
            mode: Some(OpenaiPromptCacheMode::Explicit),
            ttl: Some(OpenaiResponsesPromptCacheTtl::H12),
        })
    );
    assert_eq!(out.prompt_cache_retention, None);
    assert_eq!(out.temperature, Some(2.0));
    assert_eq!(out.top_p, Some(0.8));
    assert_eq!(out.parallel_tool_calls, Some(true));
}
