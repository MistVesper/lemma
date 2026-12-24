//! Parameter catalog validation, normalization, and turn resolution invariants.

use std::collections::HashMap;

use lemma_core::{
    ApiFormat, BuiltinWebSearchWire, CacheControlWire, ModelCapabilities, PARAM_CATALOG,
    ParamDomain, ParamSpec, ParamValue, ParamViolation, PromptCacheWire, TurnParams, WebSearchMode,
    new_model_defaults, resolve_turn_params, validate_and_normalize_params,
};
use serde_json::json;

#[test]
fn every_catalog_template_passes_validation() {
    for entry in PARAM_CATALOG {
        let key_str = entry.key.as_str();
        let spec = entry.template.to_param_spec(entry.key);
        let normalized = validate_and_normalize_params(entry.api_format, vec![spec.clone()]);
        assert_eq!(
            normalized,
            Ok(vec![spec]),
            "{:?} / {key_str}",
            entry.api_format
        );
    }
}

#[test]
fn validation_rejects_inverted_bounds_nan_duplicates_and_bad_choices() {
    let bad_cases = [
        ParamSpec {
            key: "unknown".to_owned(),
            domain: ParamDomain::Bool {
                default_value: None,
            },
        },
        ParamSpec {
            key: "effort".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["low".to_owned()],
                default_value: None,
            },
        },
        ParamSpec {
            key: "temperature".to_owned(),
            domain: ParamDomain::FloatRange {
                min: 2.0,
                max: 1.0,
                default_value: None,
            },
        },
        ParamSpec {
            key: "temperature".to_owned(),
            domain: ParamDomain::FloatRange {
                min: f64::NAN,
                max: 1.0,
                default_value: None,
            },
        },
        ParamSpec {
            key: "temperature".to_owned(),
            domain: ParamDomain::FloatRange {
                min: 0.0,
                max: 1.0,
                default_value: Some(1.5),
            },
        },
        ParamSpec {
            key: "max_completion_tokens".to_owned(),
            domain: ParamDomain::IntRange {
                min: Some(0),
                max: Some(100),
                default_value: None,
            },
        },
        ParamSpec {
            key: "max_completion_tokens".to_owned(),
            domain: ParamDomain::IntRange {
                min: Some(200),
                max: Some(100),
                default_value: None,
            },
        },
        ParamSpec {
            key: "max_completion_tokens".to_owned(),
            domain: ParamDomain::IntRange {
                min: Some(1),
                max: Some(100),
                default_value: Some(200),
            },
        },
        ParamSpec {
            key: "reasoning_effort".to_owned(),
            domain: ParamDomain::Enum {
                values: Vec::new(),
                default_value: None,
            },
        },
        ParamSpec {
            key: "reasoning_effort".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["bogus".to_owned()],
                default_value: None,
            },
        },
        ParamSpec {
            key: "reasoning_effort".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["low".to_owned(), "low".to_owned()],
                default_value: None,
            },
        },
        ParamSpec {
            key: "reasoning_effort".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["low".to_owned()],
                default_value: Some("high".to_owned()),
            },
        },
        ParamSpec {
            key: "stop".to_owned(),
            domain: ParamDomain::StringList { max_items: 0 },
        },
        ParamSpec {
            key: "stop".to_owned(),
            domain: ParamDomain::StringList { max_items: -1 },
        },
        ParamSpec {
            key: "stream".to_owned(),
            domain: ParamDomain::StringList { max_items: 2 },
        },
    ];
    for bad in bad_cases {
        assert!(
            validate_and_normalize_params(ApiFormat::OpenAiChatCompletions, vec![bad.clone()])
                .is_err(),
            "expected rejection for {bad:?}"
        );
    }

    let dup = ParamSpec {
        key: "stream".to_owned(),
        domain: ParamDomain::Bool {
            default_value: Some(true),
        },
    };
    assert!(
        validate_and_normalize_params(ApiFormat::OpenAiChatCompletions, vec![dup.clone(), dup])
            .is_err(),
        "duplicate keys rejected"
    );
}

#[test]
fn a_rejected_parameter_states_whether_a_user_can_fix_it() {
    let unsupported = validate_and_normalize_params(
        ApiFormat::OpenAiChatCompletions,
        vec![ParamSpec {
            key: "reasoning_effort".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["bogus".to_owned()],
                default_value: None,
            },
        }],
    );
    let out_of_range = validate_and_normalize_params(
        ApiFormat::OpenAiChatCompletions,
        vec![ParamSpec {
            key: "temperature".to_owned(),
            domain: ParamDomain::FloatRange {
                min: 2.0,
                max: 1.0,
                default_value: None,
            },
        }],
    );

    let Err(unsupported) = unsupported else {
        panic!("a choice outside the catalog must be rejected");
    };
    let Err(out_of_range) = out_of_range else {
        panic!("inverted bounds must be rejected");
    };
    assert_eq!(
        unsupported.violation,
        ParamViolation::Unsupported,
        "{unsupported:?}"
    );
    assert_eq!(
        out_of_range.violation,
        ParamViolation::OutOfRange,
        "{out_of_range:?}"
    );
}

#[test]
fn derive_handles_anthropic_thinking_tool_choice_downgrade_and_composite_caches() {
    let specs = vec![
        ParamSpec {
            key: "thinking".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["adaptive".to_owned(), "disabled".to_owned()],
                default_value: Some("adaptive".to_owned()),
            },
        },
        ParamSpec {
            key: "tool_choice".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["auto".to_owned(), "any".to_owned()],
                default_value: Some("any".to_owned()),
            },
        },
        ParamSpec {
            key: "cache_control".to_owned(),
            domain: ParamDomain::Bool {
                default_value: Some(true),
            },
        },
        ParamSpec {
            key: "cache_control_ttl".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["5m".to_owned(), "1h".to_owned()],
                default_value: Some("1h".to_owned()),
            },
        },
    ];
    let caps = ModelCapabilities {
        tools: true,
        deepseek_web_search: true,
        ..Default::default()
    };
    let plan = resolve_turn_params(
        ApiFormat::AnthropicMessages,
        caps,
        &specs,
        &TurnParams::ModelDefaults,
        WebSearchMode::Builtin,
    );
    assert!(plan.thinking_enabled, "thinking enabled");
    assert!(!plan.local_web_search, "builtin disables local search");
    assert!(
        !plan.local_web_fetch,
        "deepseek builtin disables local fetch"
    );
    let wire = plan.wire;
    assert_eq!(
        wire.tool_choice.as_deref(),
        Some("auto"),
        "Anthropic thinking downgrades forced any to auto"
    );
    assert_eq!(
        wire.cache_control,
        Some(CacheControlWire {
            ttl: Some("1h".to_owned())
        }),
        "composite cache_control assembled"
    );
    assert_eq!(
        wire.builtin_web_search,
        Some(BuiltinWebSearchWire::DeepSeek),
        "deepseek builtin fallback"
    );
}

#[test]
fn derive_handles_openai_and_gemini_precedence_and_explicit_clamping() {
    let openai_specs = vec![
        ParamSpec {
            key: "prompt_cache".to_owned(),
            domain: ParamDomain::Bool {
                default_value: None,
            },
        },
        ParamSpec {
            key: "prompt_cache_mode".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["implicit".to_owned(), "explicit".to_owned()],
                default_value: None,
            },
        },
        ParamSpec {
            key: "temperature".to_owned(),
            domain: ParamDomain::FloatRange {
                min: 0.0,
                max: 2.0,
                default_value: Some(1.0),
            },
        },
        ParamSpec {
            key: "stop".to_owned(),
            domain: ParamDomain::StringList { max_items: 2 },
        },
        ParamSpec {
            key: "tool_choice".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["required".to_owned()],
                default_value: None,
            },
        },
    ];
    let mut explicit = HashMap::new();
    explicit.insert("prompt_cache".to_owned(), ParamValue::Bool(true));
    explicit.insert(
        "prompt_cache_mode".to_owned(),
        ParamValue::Str("explicit".to_owned()),
    );
    explicit.insert("temperature".to_owned(), ParamValue::Float(9.5));
    explicit.insert(
        "stop".to_owned(),
        ParamValue::Strings(vec![
            String::new(),
            "A".to_owned(),
            "B".to_owned(),
            "C".to_owned(),
        ]),
    );
    explicit.insert(
        "tool_choice".to_owned(),
        ParamValue::Str("required".to_owned()),
    );

    let plan = resolve_turn_params(
        ApiFormat::OpenAiChatCompletions,
        ModelCapabilities::default(),
        &openai_specs,
        &TurnParams::Explicit(explicit),
        WebSearchMode::Tool,
    );
    let wire = plan.wire;
    assert_eq!(wire.temperature, Some(2.0), "clamped to max");
    assert_eq!(wire.stop, vec!["A", "B"], "empty filtered and capped to 2");
    assert_eq!(
        wire.prompt_cache,
        Some(PromptCacheWire {
            mode: Some("explicit".to_owned()),
            ttl: None,
        }),
        "prompt_cache derived"
    );
    assert_eq!(wire.tool_choice.as_deref(), Some("required"));

    let gemini_specs = vec![
        ParamSpec {
            key: "thinking_level".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["HIGH".to_owned()],
                default_value: Some("HIGH".to_owned()),
            },
        },
        ParamSpec {
            key: "thinking_budget".to_owned(),
            domain: ParamDomain::IntRange {
                min: Some(-1),
                max: Some(8192),
                default_value: Some(4096),
            },
        },
        ParamSpec {
            key: "function_calling_mode".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["ANY".to_owned()],
                default_value: Some("ANY".to_owned()),
            },
        },
    ];
    let gemini_plan = resolve_turn_params(
        ApiFormat::GoogleGenerativeAi,
        ModelCapabilities {
            tools: true,
            google_search: true,
            url_context: true,
            ..Default::default()
        },
        &gemini_specs,
        &TurnParams::ModelDefaults,
        WebSearchMode::Builtin,
    );
    let gemini = gemini_plan.wire;
    assert_eq!(gemini.thinking_level.as_deref(), Some("HIGH"), "level kept");
    assert_eq!(
        gemini.thinking_budget, None,
        "budget suppressed when level set"
    );
    assert_eq!(gemini.function_calling_mode.as_deref(), Some("ANY"));
}

#[test]
fn new_models_start_from_the_defaults_their_format_requires() -> Result<(), serde_json::Error> {
    let stream = json!({ "key": "stream", "domain": { "kind": "bool", "default_value": true } });
    let store = json!({ "key": "store", "domain": { "kind": "bool", "default_value": false } });
    let unset_store = json!({ "key": "store", "domain": { "kind": "bool" } });
    let max_tokens = json!({ "key": "max_tokens", "domain": {
        "kind": "int_range", "min": 1, "max": 32_768, "default_value": 32_768
    } });
    let tools = ModelCapabilities {
        tools: true,
        ..Default::default()
    };
    for (format, capabilities, params) in [
        (
            ApiFormat::OpenAiChatCompletions,
            ModelCapabilities {
                stream_include_usage: true,
                ..tools
            },
            json!([stream, unset_store]),
        ),
        (
            ApiFormat::OpenAiResponses,
            ModelCapabilities {
                inline_instructions: true,
                ..tools
            },
            json!([stream, store]),
        ),
        (
            ApiFormat::AnthropicMessages,
            tools,
            json!([stream, max_tokens]),
        ),
        (ApiFormat::GoogleGenerativeAi, tools, json!([stream, store])),
    ] {
        let (default_capabilities, default_params) = new_model_defaults(format);
        assert_eq!(default_capabilities, capabilities, "{format:?}");
        assert_eq!(serde_json::to_value(&default_params)?, params, "{format:?}");
        assert_eq!(
            validate_and_normalize_params(format, default_params.clone()),
            Ok(default_params),
            "{format:?} defaults are valid and in catalog order"
        );
    }
    Ok(())
}

#[test]
fn thinking_is_replayed_unless_a_sent_parameter_turns_it_off() {
    use ApiFormat::{
        AnthropicMessages, GoogleGenerativeAi, OpenAiChatCompletions, OpenAiResponses,
    };

    let text = |value: &str| ParamValue::Str(value.to_owned());
    for (format, key, value, expected) in [
        (
            OpenAiChatCompletions,
            "temperature",
            ParamValue::Int(1),
            true,
        ),
        (OpenAiChatCompletions, "thinking", text("enabled"), true),
        (OpenAiChatCompletions, "thinking", text("disabled"), false),
        (
            OpenAiChatCompletions,
            "enable_thinking",
            ParamValue::Bool(false),
            false,
        ),
        (
            OpenAiChatCompletions,
            "reasoning_effort",
            text("none"),
            false,
        ),
        (OpenAiResponses, "reasoning_effort", text("none"), false),
        (OpenAiResponses, "reasoning_effort", text("low"), true),
        (AnthropicMessages, "thinking", text("disabled"), false),
        (AnthropicMessages, "thinking", text("between_tools"), true),
        (
            GoogleGenerativeAi,
            "thinking_budget",
            ParamValue::Int(0),
            false,
        ),
        (
            GoogleGenerativeAi,
            "thinking_budget",
            ParamValue::Int(-1),
            true,
        ),
    ] {
        let specs: Vec<ParamSpec> = PARAM_CATALOG
            .iter()
            .filter(|entry| entry.api_format == format && entry.key.as_str() == key)
            .map(|entry| entry.template.to_param_spec(entry.key))
            .collect();
        let thinking_enabled = |params: HashMap<String, ParamValue>| {
            resolve_turn_params(
                format,
                ModelCapabilities::default(),
                &specs,
                &TurnParams::Explicit(params),
                WebSearchMode::Off,
            )
            .thinking_enabled
        };

        assert!(thinking_enabled(HashMap::new()), "{format:?} without {key}");
        let sent = HashMap::from([(key.to_owned(), value.clone())]);
        assert_eq!(
            thinking_enabled(sent),
            expected,
            "{format:?} {key} {value:?}"
        );
    }
}

#[test]
fn derive_covers_remaining_keys_builtin_fallbacks_and_domain_mismatches() {
    let specs = vec![
        ParamSpec {
            key: "unknown_future_key".to_owned(),
            domain: ParamDomain::Bool {
                default_value: Some(true),
            },
        },
        ParamSpec {
            key: "reasoning_context".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["full".to_owned()],
                default_value: Some("full".to_owned()),
            },
        },
        ParamSpec {
            key: "reasoning_mode".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["auto".to_owned()],
                default_value: Some("auto".to_owned()),
            },
        },
        ParamSpec {
            key: "speed".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["fast".to_owned()],
                default_value: Some("fast".to_owned()),
            },
        },
        ParamSpec {
            key: "text_verbosity".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["medium".to_owned()],
                default_value: Some("medium".to_owned()),
            },
        },
        ParamSpec {
            key: "max_tool_calls".to_owned(),
            domain: ParamDomain::IntRange {
                min: Some(1),
                max: Some(16),
                default_value: Some(4),
            },
        },
        ParamSpec {
            key: "parallel_tool_calls".to_owned(),
            domain: ParamDomain::Bool {
                default_value: Some(true),
            },
        },
        ParamSpec {
            key: "disable_parallel_tool_use".to_owned(),
            domain: ParamDomain::Bool {
                default_value: Some(true),
            },
        },
        ParamSpec {
            key: "prompt_cache".to_owned(),
            domain: ParamDomain::Bool {
                default_value: Some(true),
            },
        },
        ParamSpec {
            key: "prompt_cache_ttl".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["30m".to_owned()],
                default_value: Some("30m".to_owned()),
            },
        },
        ParamSpec {
            key: "web_search_max_uses".to_owned(),
            domain: ParamDomain::IntRange {
                min: Some(1),
                max: Some(10),
                default_value: Some(5),
            },
        },
        ParamSpec {
            key: "temperature".to_owned(),
            domain: ParamDomain::FloatRange {
                min: 0.0,
                max: 2.0,
                default_value: Some(0.5),
            },
        },
        ParamSpec {
            key: "top_p".to_owned(),
            domain: ParamDomain::FloatRange {
                min: 0.0,
                max: 1.0,
                default_value: Some(0.5),
            },
        },
        ParamSpec {
            key: "top_k".to_owned(),
            domain: ParamDomain::IntRange {
                min: Some(1),
                max: Some(100),
                default_value: Some(40),
            },
        },
        ParamSpec {
            key: "frequency_penalty".to_owned(),
            domain: ParamDomain::FloatRange {
                min: -2.0,
                max: 2.0,
                default_value: Some(0.25),
            },
        },
        ParamSpec {
            key: "presence_penalty".to_owned(),
            domain: ParamDomain::FloatRange {
                min: -2.0,
                max: 2.0,
                default_value: Some(0.25),
            },
        },
        ParamSpec {
            key: "seed".to_owned(),
            domain: ParamDomain::IntRange {
                min: None,
                max: None,
                default_value: Some(7),
            },
        },
        ParamSpec {
            key: "media_resolution".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["high".to_owned()],
                default_value: Some("high".to_owned()),
            },
        },
        ParamSpec {
            key: "stop_sequences".to_owned(),
            domain: ParamDomain::StringList { max_items: 4 },
        },
        ParamSpec {
            key: "function_calling_mode".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["AUTO".to_owned()],
                default_value: Some("AUTO".to_owned()),
            },
        },
        ParamSpec {
            key: "thinking".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["disabled".to_owned()],
                default_value: Some("disabled".to_owned()),
            },
        },
        ParamSpec {
            key: "thinking_display".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["summarized".to_owned()],
                default_value: Some("summarized".to_owned()),
            },
        },
        ParamSpec {
            key: "thinking_budget_tokens".to_owned(),
            domain: ParamDomain::IntRange {
                min: Some(1024),
                max: Some(8192),
                default_value: Some(2048),
            },
        },
    ];

    let defaults_plan = resolve_turn_params(
        ApiFormat::AnthropicMessages,
        ModelCapabilities::default(),
        &specs,
        &TurnParams::ModelDefaults,
        WebSearchMode::Builtin,
    );
    let d0 = defaults_plan.wire;
    assert_eq!(d0.reasoning_context.as_deref(), Some("full"));
    assert_eq!(d0.reasoning_mode.as_deref(), Some("auto"));
    assert_eq!(d0.speed.as_deref(), Some("fast"));
    assert_eq!(d0.text_verbosity.as_deref(), Some("medium"));
    assert_eq!(d0.max_tool_calls, Some(4));
    assert_eq!(d0.parallel_tool_calls, Some(true));
    assert_eq!(d0.disable_parallel_tool_use, Some(true));
    assert_eq!(d0.temperature, Some(0.5));
    assert_eq!(d0.top_p, Some(0.5));
    assert_eq!(d0.top_k, Some(40));
    assert_eq!(d0.frequency_penalty, Some(0.25));
    assert_eq!(d0.presence_penalty, Some(0.25));
    assert_eq!(d0.seed, Some(7));
    assert_eq!(d0.media_resolution.as_deref(), Some("high"));
    assert_eq!(d0.function_calling_mode.as_deref(), Some("AUTO"));
    assert_eq!(d0.thinking_display, None, "disabled clears display");
    assert_eq!(d0.thinking_budget_tokens, None, "non-enabled clears budget");
    assert_eq!(
        d0.builtin_web_search,
        Some(BuiltinWebSearchWire::Anthropic { max_uses: Some(5) })
    );

    let mut explicit = HashMap::new();
    explicit.insert("web_search_max_uses".to_owned(), ParamValue::Int(3));
    explicit.insert("temperature".to_owned(), ParamValue::Int(1));
    explicit.insert(
        "stop_sequences".to_owned(),
        ParamValue::Strings(vec!["END".to_owned()]),
    );
    explicit.insert("top_p".to_owned(), ParamValue::Bool(true));
    let explicit_plan = resolve_turn_params(
        ApiFormat::AnthropicMessages,
        ModelCapabilities::default(),
        &specs,
        &TurnParams::Explicit(explicit),
        WebSearchMode::Builtin,
    );
    let e0 = explicit_plan.wire;
    assert_eq!(e0.temperature, Some(1.0), "int coerced into float range");
    assert_eq!(e0.top_p, None, "mismatched param value ignored");
    assert_eq!(e0.stop_sequences, vec!["END"]);
    assert_eq!(
        e0.builtin_web_search,
        Some(BuiltinWebSearchWire::Anthropic { max_uses: Some(3) })
    );

    let oc_deepseek = resolve_turn_params(
        ApiFormat::OpenAiChatCompletions,
        ModelCapabilities {
            deepseek_web_search: true,
            ..Default::default()
        },
        &[],
        &TurnParams::ModelDefaults,
        WebSearchMode::Builtin,
    );
    assert_eq!(
        oc_deepseek.wire.builtin_web_search,
        Some(BuiltinWebSearchWire::DeepSeek)
    );
    let oc_glm = resolve_turn_params(
        ApiFormat::OpenAiChatCompletions,
        ModelCapabilities {
            glm_web_search: true,
            ..Default::default()
        },
        &[],
        &TurnParams::ModelDefaults,
        WebSearchMode::Builtin,
    );
    assert_eq!(
        oc_glm.wire.builtin_web_search,
        Some(BuiltinWebSearchWire::Glm)
    );
    let oc_none = resolve_turn_params(
        ApiFormat::OpenAiChatCompletions,
        ModelCapabilities::default(),
        &[],
        &TurnParams::ModelDefaults,
        WebSearchMode::Builtin,
    );
    assert_eq!(oc_none.wire.builtin_web_search, None);
    let an_none = resolve_turn_params(
        ApiFormat::AnthropicMessages,
        ModelCapabilities::default(),
        &[],
        &TurnParams::ModelDefaults,
        WebSearchMode::Builtin,
    );
    assert_eq!(an_none.wire.builtin_web_search, None);

    let mismatched_specs = vec![
        ParamSpec {
            key: "stream".to_owned(),
            domain: ParamDomain::IntRange {
                min: None,
                max: None,
                default_value: Some(1),
            },
        },
        ParamSpec {
            key: "seed".to_owned(),
            domain: ParamDomain::Bool {
                default_value: Some(true),
            },
        },
        ParamSpec {
            key: "temperature".to_owned(),
            domain: ParamDomain::Bool {
                default_value: Some(true),
            },
        },
        ParamSpec {
            key: "reasoning_effort".to_owned(),
            domain: ParamDomain::Bool {
                default_value: Some(true),
            },
        },
        ParamSpec {
            key: "stop".to_owned(),
            domain: ParamDomain::Bool {
                default_value: Some(true),
            },
        },
        ParamSpec {
            key: "top_p".to_owned(),
            domain: ParamDomain::FloatRange {
                min: 2.0,
                max: 1.0,
                default_value: Some(1.5),
            },
        },
        ParamSpec {
            key: "web_search_context_size".to_owned(),
            domain: ParamDomain::Bool {
                default_value: Some(true),
            },
        },
        ParamSpec {
            key: "web_search_max_uses".to_owned(),
            domain: ParamDomain::Bool {
                default_value: Some(true),
            },
        },
    ];
    let bad_oc = resolve_turn_params(
        ApiFormat::OpenAiChatCompletions,
        ModelCapabilities::default(),
        &mismatched_specs,
        &TurnParams::ModelDefaults,
        WebSearchMode::Builtin,
    );
    let b0 = bad_oc.wire;
    assert_eq!(b0.stream, None);
    assert_eq!(b0.seed, None);
    assert_eq!(b0.temperature, None);
    assert_eq!(b0.reasoning_effort, None);
    assert!(b0.stop.is_empty());
    assert_eq!(b0.top_p, Some(1.5), "inverted float range returns value");
    assert_eq!(
        b0.builtin_web_search,
        Some(BuiltinWebSearchWire::Openai { context_size: None })
    );
    let bad_an = resolve_turn_params(
        ApiFormat::AnthropicMessages,
        ModelCapabilities::default(),
        &mismatched_specs,
        &TurnParams::ModelDefaults,
        WebSearchMode::Builtin,
    );
    assert_eq!(
        bad_an.wire.builtin_web_search,
        Some(BuiltinWebSearchWire::Anthropic { max_uses: None })
    );

    let enabled_thinking = vec![
        ParamSpec {
            key: "thinking".to_owned(),
            domain: ParamDomain::Enum {
                values: vec!["enabled".to_owned()],
                default_value: Some("enabled".to_owned()),
            },
        },
        ParamSpec {
            key: "thinking_budget_tokens".to_owned(),
            domain: ParamDomain::IntRange {
                min: Some(1024),
                max: Some(8192),
                default_value: Some(2048),
            },
        },
    ];
    let enabled_plan = resolve_turn_params(
        ApiFormat::AnthropicMessages,
        ModelCapabilities::default(),
        &enabled_thinking,
        &TurnParams::ModelDefaults,
        WebSearchMode::Off,
    );
    assert_eq!(
        enabled_plan.wire.thinking_budget_tokens,
        Some(2048),
        "enabled thinking keeps budget tokens"
    );
}
