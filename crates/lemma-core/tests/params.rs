//! Parameter catalog validation, normalization, and turn resolution invariants.

use std::collections::BTreeMap;

use lemma_core::{
    ApiFormat, BuiltinWebSearchWire, CacheControlWire, ModelCapabilities, PARAM_CATALOG,
    ParamDomain, ParamKey, ParamSpec, ParamValue, PromptCacheWire, TurnParams, WebSearchMode,
    find_catalog_entry, resolve_turn_params, unlisted_model_defaults,
    validate_and_normalize_params,
};

#[test]
fn every_catalog_template_passes_validation_and_round_trips_key() {
    for entry in PARAM_CATALOG {
        let key_str = entry.key.as_str();
        assert_eq!(ParamKey::parse(key_str), Some(entry.key), "{key_str}");
        assert!(
            find_catalog_entry(entry.api_format, entry.key).is_some(),
            "{key_str}"
        );
        let spec = entry.template.to_param_spec(entry.key);
        let normalized = validate_and_normalize_params(entry.api_format, vec![spec.clone()]);
        assert_eq!(
            normalized,
            Ok(vec![spec]),
            "{:?} / {key_str}",
            entry.api_format
        );
    }
    assert_eq!(ParamKey::parse("nonexistent"), None, "unknown key");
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
            key: "stream".to_owned(),
            domain: ParamDomain::StringList { max_items: 2 },
        },
    ];
    for bad in bad_cases {
        assert!(
            validate_and_normalize_params(ApiFormat::OpenAiCompatible, vec![bad.clone()]).is_err(),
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
        validate_and_normalize_params(ApiFormat::OpenAiCompatible, vec![dup.clone(), dup]).is_err(),
        "duplicate keys rejected"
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
                values: vec![
                    "auto".to_owned(),
                    "any".to_owned(),
                    "any_first_step".to_owned(),
                ],
                default_value: Some("any_first_step".to_owned()),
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
        ApiFormat::Anthropic,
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
    let step0 = plan.step_params.for_step(0);
    assert_eq!(
        step0.tool_choice.as_deref(),
        Some("auto"),
        "Anthropic thinking downgrades forced any to auto"
    );
    assert_eq!(
        step0.cache_control,
        Some(CacheControlWire {
            ttl: Some("1h".to_owned())
        }),
        "composite cache_control assembled"
    );
    assert_eq!(
        step0.builtin_web_search,
        Some(BuiltinWebSearchWire::DeepSeek),
        "deepseek builtin fallback"
    );
    assert_eq!(
        plan.step_params.for_step(1).tool_choice,
        None,
        "first_step omitted on step > 0"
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
                values: vec!["required_first_step".to_owned()],
                default_value: None,
            },
        },
    ];
    let mut explicit = BTreeMap::new();
    explicit.insert("prompt_cache".to_owned(), ParamValue::Bool(true));
    explicit.insert(
        "prompt_cache_mode".to_owned(),
        ParamValue::Str("explicit".to_owned()),
    );
    explicit.insert("temperature".to_owned(), ParamValue::Float(9.5));
    explicit.insert(
        "stop".to_owned(),
        ParamValue::List(vec![
            String::new(),
            "A".to_owned(),
            "B".to_owned(),
            "C".to_owned(),
        ]),
    );
    explicit.insert(
        "tool_choice".to_owned(),
        ParamValue::Str("required_first_step".to_owned()),
    );

    let plan = resolve_turn_params(
        ApiFormat::OpenAiCompatible,
        ModelCapabilities::default(),
        &openai_specs,
        &TurnParams::Explicit(explicit),
        WebSearchMode::Tool,
    );
    let step0 = plan.step_params.for_step(0);
    assert_eq!(step0.temperature, Some(2.0), "clamped to max");
    assert_eq!(step0.stop, vec!["A", "B"], "empty filtered and capped to 2");
    assert_eq!(
        step0.prompt_cache,
        Some(PromptCacheWire {
            mode: Some("explicit".to_owned()),
            ttl: None,
        }),
        "prompt_cache derived"
    );
    assert_eq!(step0.tool_choice.as_deref(), Some("required"), "step 0");
    assert_eq!(plan.step_params.for_step(1).tool_choice, None, "step 1");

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
                values: vec!["ANY_FIRST_STEP".to_owned()],
                default_value: Some("ANY_FIRST_STEP".to_owned()),
            },
        },
    ];
    let gplan = resolve_turn_params(
        ApiFormat::Gemini,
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
    let g0 = gplan.step_params.for_step(0);
    assert_eq!(g0.thinking_level.as_deref(), Some("HIGH"), "level kept");
    assert_eq!(g0.thinking_budget, None, "budget suppressed when level set");
    assert_eq!(g0.function_calling_mode.as_deref(), Some("ANY"), "step 0");
    assert_eq!(
        gplan.step_params.for_step(1).function_calling_mode,
        None,
        "step 1"
    );

    for fmt in ApiFormat::ALL {
        let (caps, unlisted_specs) = unlisted_model_defaults(fmt, true);
        assert!(caps.tools, "{fmt:?}");
        assert!(
            validate_and_normalize_params(fmt, unlisted_specs).is_ok(),
            "{fmt:?}"
        );
    }
}
