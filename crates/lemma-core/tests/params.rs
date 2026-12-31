//! Parameter catalog validation, normalization, and new-model defaults.

use lemma_core::{
    ApiFormat, CapabilityKey, PARAM_CATALOG, ParamDomain, ParamSpec, ParamViolation,
    new_model_defaults, validate_and_normalize_capabilities, validate_and_normalize_params,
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
            key: "max_completion_tokens".to_owned(),
            domain: ParamDomain::IntRange {
                min: Some(10),
                max: None,
                default_value: Some(9),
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
fn a_model_may_declare_bounds_beyond_the_catalog_template() {
    let range = |key: &str, min, max, default_value| ParamSpec {
        key: key.to_owned(),
        domain: ParamDomain::IntRange {
            min,
            max,
            default_value,
        },
    };
    for spec in [
        range("thinking_budget_tokens", Some(1), Some(512), Some(256)),
        range("thinking_budget_tokens", None, Some(512), None),
        range("max_tokens", Some(1), Some(1_000_000), Some(200_000)),
        range("max_tokens", Some(1), None, Some(200_000)),
        ParamSpec {
            key: "stop_sequences".to_owned(),
            domain: ParamDomain::StringList { max_items: 65 },
        },
    ] {
        assert_eq!(
            validate_and_normalize_params(ApiFormat::AnthropicMessages, vec![spec.clone()]),
            Ok(vec![spec])
        );
    }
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
fn new_models_start_from_the_defaults_their_format_requires() -> Result<(), serde_json::Error> {
    let stream = json!({ "key": "stream", "domain": { "kind": "bool", "default_value": true } });
    let store = json!({ "key": "store", "domain": { "kind": "bool", "default_value": false } });
    let unset_store = json!({ "key": "store", "domain": { "kind": "bool" } });
    let max_tokens = json!({ "key": "max_tokens", "domain": {
        "kind": "int_range", "min": 1, "default_value": 32_768
    } });
    let tools = vec![CapabilityKey::Tools];
    for (format, capabilities, params) in [
        (
            ApiFormat::OpenAiChatCompletions,
            vec![CapabilityKey::Tools, CapabilityKey::StreamIncludeUsage],
            json!([stream, unset_store]),
        ),
        (
            ApiFormat::OpenAiResponses,
            vec![CapabilityKey::Tools, CapabilityKey::InlineInstructions],
            json!([stream, store]),
        ),
        (
            ApiFormat::AnthropicMessages,
            tools.clone(),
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
        assert_eq!(
            validate_and_normalize_capabilities(format, capabilities.clone()),
            Ok(capabilities),
            "{format:?} default capabilities are valid and in catalog order"
        );
    }
    Ok(())
}

#[test]
fn capabilities_are_sorted_in_catalog_order_and_repeated_or_foreign_ones_rejected() {
    use CapabilityKey::{GoogleSearch, ImageInput, InlineInstructions, Tools};

    let format = ApiFormat::AnthropicMessages;
    assert_eq!(
        validate_and_normalize_capabilities(format, vec![ImageInput, InlineInstructions, Tools]),
        Ok(vec![Tools, InlineInstructions, ImageInput])
    );
    for (capabilities, key) in [
        (vec![Tools, ImageInput, Tools], "tools"),
        (vec![Tools, GoogleSearch], "google_search"),
    ] {
        let error = validate_and_normalize_capabilities(format, capabilities).err();
        assert_eq!(
            error.map(|error| (error.key, error.violation)),
            Some((key.to_owned(), ParamViolation::Unsupported))
        );
    }
}
