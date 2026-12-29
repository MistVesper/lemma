//! Request parameter controls derived from a model's declarations and a session's states.

use std::collections::HashMap;

use lemma_core::{
    ApiFormat, ParamControl, ParamDomain, ParamSpec, ParamState, ParamValue, TurnParams,
    WebSearchMode, param_controls, turn_params,
};
use serde_json::{Value, json};

type States = HashMap<String, ParamState>;

/// Parameters in the JSON form models are stored in.
fn chat_specs() -> Result<Vec<ParamSpec>, serde_json::Error> {
    serde_json::from_value(json!([
        { "key": "reasoning_effort", "domain": {
            "kind": "enum", "values": ["low", "medium", "high"], "default_value": "medium"
        } },
        { "key": "thinking", "domain": { "kind": "enum", "values": ["enabled"] } },
        { "key": "unknown_choice", "domain": { "kind": "enum", "values": ["a"] } },
        { "key": "verbosity", "domain": { "kind": "enum", "values": [] } },
        { "key": "web_search_context_size", "domain": {
            "kind": "enum", "values": ["low", "medium"], "default_value": "medium"
        } },
        { "key": "max_completion_tokens", "domain": { "kind": "int_range", "min": 1, "max": 16_384 } },
        { "key": "top_k", "domain": { "kind": "int_range" } },
        { "key": "temperature", "domain": { "kind": "float_range", "min": 0.0, "max": 2.0 } },
        { "key": "top_p", "domain": { "kind": "float_range", "min": 0.0, "max": 1.0 } },
        { "key": "stop", "domain": { "kind": "string_list", "max_items": 4 } },
        { "key": "stop_sequences", "domain": { "kind": "string_list", "max_items": 2 } },
        { "key": "effort", "domain": { "kind": "enum", "values": ["low"] } },
        { "key": "stream", "domain": { "kind": "bool", "default_value": true } },
        { "key": "store", "domain": { "kind": "bool" } }
    ]))
}

/// The states of the chat model's controls, as JSON by parameter name.
fn states_of(stored: Value) -> Result<Value, serde_json::Error> {
    let stored: States = serde_json::from_value(stored)?;
    param_controls(ApiFormat::OpenAiChatCompletions, &chat_specs()?, &stored)
        .iter()
        .map(|control| Ok((control.name.clone(), serde_json::to_value(control.state())?)))
        .collect()
}

/// The state of the only control of a parameter with `domain`.
fn state_of(key: &str, domain: ParamDomain, stored: Option<ParamState>) -> Option<ParamState> {
    let spec = ParamSpec {
        key: key.to_owned(),
        domain,
    };
    let stored = stored.map(|state| (key.to_owned(), state));
    param_controls(
        ApiFormat::GoogleGenerativeAi,
        &[spec],
        &stored.into_iter().collect(),
    )
    .first()
    .map(|control| control.state().clone())
}

#[test]
fn states_start_from_model_defaults_and_skip_uncataloged_keys_and_empty_choices()
-> Result<(), serde_json::Error> {
    assert_eq!(
        states_of(json!({}))?,
        json!({
            "reasoning_effort": { "kind": "choice", "on": true, "value": "medium" },
            "thinking": { "kind": "choice", "on": false, "value": "enabled" },
            "web_search_context_size": { "kind": "choice", "on": true, "value": "medium" },
            "max_completion_tokens": { "kind": "int", "on": false, "value": 1 },
            "top_k": { "kind": "int", "on": false, "value": 0 },
            "temperature": { "kind": "float", "on": false, "value": 0.0 },
            "top_p": { "kind": "float", "on": false, "value": 0.0 },
            "stop": { "kind": "list", "on": false, "value": [] },
            "stream": { "kind": "bool", "on": true, "value": true },
            "store": { "kind": "bool", "on": false, "value": true }
        })
    );
    Ok(())
}

#[test]
fn stored_states_are_fitted_to_the_domains_and_keep_their_switch() -> Result<(), serde_json::Error>
{
    let states = states_of(json!({
        "reasoning_effort": { "kind": "choice", "on": true, "value": "xhigh" },
        "thinking": { "kind": "choice", "on": true, "value": "enabled" },
        "max_completion_tokens": { "kind": "int", "on": true, "value": 99_999 },
        "top_k": { "kind": "int", "on": true, "value": -7 },
        "temperature": { "kind": "float", "on": true, "value": 5.5 },
        "top_p": { "kind": "float", "on": false, "value": -1 },
        "stop": { "kind": "list", "on": true, "value": ["a", "b", "c", "d", "e"] },
        "stream": { "kind": "bool", "on": false, "value": false },
        "store": { "kind": "int", "on": true, "value": 3 }
    }))?;

    assert_eq!(
        states,
        json!({
            "reasoning_effort": { "kind": "choice", "on": true, "value": "medium" },
            "thinking": { "kind": "choice", "on": true, "value": "enabled" },
            "web_search_context_size": { "kind": "choice", "on": true, "value": "medium" },
            "max_completion_tokens": { "kind": "int", "on": true, "value": 16_384 },
            "top_k": { "kind": "int", "on": true, "value": -7 },
            "temperature": { "kind": "float", "on": true, "value": 2.0 },
            "top_p": { "kind": "float", "on": false, "value": 0.0 },
            "stop": { "kind": "list", "on": true, "value": ["a", "b", "c", "d"] },
            "stream": { "kind": "bool", "on": false, "value": false },
            "store": { "kind": "bool", "on": true, "value": true }
        })
    );
    Ok(())
}

#[test]
fn an_integer_without_a_value_starts_at_one_or_its_nearest_bound() {
    let int = |on, value| Some(ParamState::Int { on, value });
    for (min, max, default_value, expected) in [
        (Some(-1), Some(32_768), None, int(false, 1)),
        (Some(1024), Some(8192), None, int(false, 1024)),
        (Some(-8), Some(0), None, int(false, 0)),
        (None, Some(16), None, int(false, 1)),
        (Some(-8), None, None, int(false, -8)),
        (Some(1), Some(100), Some(40), int(true, 40)),
    ] {
        let domain = ParamDomain::IntRange {
            min,
            max,
            default_value,
        };
        assert_eq!(
            state_of("thinking_budget", domain.clone(), None),
            expected,
            "{domain:?}"
        );
    }
    let bounded = ParamDomain::IntRange {
        min: Some(1),
        max: Some(100),
        default_value: Some(40),
    };
    assert_eq!(
        state_of("top_k", bounded, int(false, -3)),
        int(false, 1),
        "a value below the lower bound is raised"
    );
}

#[test]
fn a_list_starts_empty_without_stored_items_and_needs_room_for_one() {
    let list = |on, items: &[&str]| {
        Some(ParamState::List {
            on,
            value: items.iter().map(|item| (*item).to_owned()).collect(),
        })
    };
    let mistyped = Some(ParamState::Bool {
        on: true,
        value: false,
    });
    for (max_items, stored, expected) in [
        (2, mistyped, list(true, &[])),
        (1, list(true, &["a", "b"]), list(true, &["a"])),
        (0, list(true, &["a"]), None),
        (-1, None, None),
    ] {
        assert_eq!(
            state_of(
                "stop_sequences",
                ParamDomain::StringList { max_items },
                stored
            ),
            expected,
            "{max_items}"
        );
    }
}

#[test]
fn a_choice_outside_the_allowed_values_falls_back_to_the_default_then_the_first() {
    let choice = |default_value: Option<&str>| ParamDomain::Enum {
        values: vec!["LOW".to_owned(), "HIGH".to_owned()],
        default_value: default_value.map(str::to_owned),
    };
    let state = |on, value: &str| {
        Some(ParamState::Choice {
            on,
            value: value.to_owned(),
        })
    };
    for (default_value, stored, expected) in [
        (Some("HIGH"), state(true, "LOW"), state(true, "LOW")),
        (Some("HIGH"), state(false, "MAX"), state(false, "HIGH")),
        (Some("GONE"), None, state(true, "LOW")),
        (None, state(true, "MAX"), state(true, "LOW")),
    ] {
        assert_eq!(
            state_of("thinking_level", choice(default_value), stored.clone()),
            expected,
            "{default_value:?} with {stored:?}"
        );
    }
}

#[test]
fn controls_carry_the_catalog_presentation_in_the_json_web_clients_read()
-> Result<(), serde_json::Error> {
    let specs: Vec<ParamSpec> = serde_json::from_value(json!([
        { "key": "prompt_cache_ttl", "domain": { "kind": "enum", "values": ["30m"] } },
        { "key": "top_p", "domain": {
            "kind": "float_range", "min": 0.0, "max": 1.0, "default_value": 0.5
        } },
        { "key": "top_k", "domain": { "kind": "int_range" } },
        { "key": "stop", "domain": { "kind": "string_list", "max_items": 2 } },
        { "key": "store", "domain": { "kind": "bool", "default_value": true } }
    ]))?;

    let controls = param_controls(ApiFormat::OpenAiChatCompletions, &specs, &States::new());

    let json = serde_json::to_value(&controls)?;
    assert_eq!(
        json,
        json!([
            {
                "name": "prompt_cache_ttl",
                "meta": {
                    "surface": "params",
                    "wire": "prompt_cache_options.ttl",
                    "group": "prompt_cache"
                },
                "kind": "choice",
                "values": ["30m"],
                "state": { "kind": "choice", "on": false, "value": "30m" }
            },
            {
                "name": "top_p",
                "meta": { "surface": "params", "wire": "top_p", "group": "" },
                "kind": "float",
                "min": 0.0,
                "max": 1.0,
                "step": 0.05,
                "defaultValue": 0.5,
                "state": { "kind": "float", "on": true, "value": 0.5 }
            },
            {
                "name": "top_k",
                "meta": { "surface": "params", "wire": "top_k", "group": "" },
                "kind": "int",
                "step": 1.0,
                "state": { "kind": "int", "on": false, "value": 0 }
            },
            {
                "name": "stop",
                "meta": { "surface": "params", "wire": "stop", "group": "" },
                "kind": "list",
                "maxItems": 2,
                "state": { "kind": "list", "on": false, "value": [] }
            },
            {
                "name": "store",
                "meta": { "surface": "params", "wire": "store", "group": "" },
                "kind": "bool",
                "defaultValue": true,
                "state": { "kind": "bool", "on": true, "value": true }
            }
        ])
    );
    assert_eq!(serde_json::from_value::<Vec<ParamControl>>(json)?, controls);
    Ok(())
}

#[test]
fn turns_send_switched_on_values_and_web_ones_only_with_builtin_search()
-> Result<(), serde_json::Error> {
    let stored: States = serde_json::from_value(json!({
        "max_completion_tokens": { "kind": "int", "on": true, "value": 4096 },
        "temperature": { "kind": "float", "on": true, "value": 0.4 },
        "stop": { "kind": "list", "on": true, "value": ["END"] }
    }))?;
    let controls = param_controls(ApiFormat::OpenAiChatCompletions, &chat_specs()?, &stored);

    let text = |value: &str| ParamValue::Str(value.to_owned());
    let mut sent = HashMap::from([
        ("reasoning_effort".to_owned(), text("medium")),
        ("max_completion_tokens".to_owned(), ParamValue::Int(4096)),
        ("temperature".to_owned(), ParamValue::Float(0.4)),
        (
            "stop".to_owned(),
            ParamValue::Strings(vec!["END".to_owned()]),
        ),
        ("stream".to_owned(), ParamValue::Bool(true)),
    ]);
    for mode in [WebSearchMode::Off, WebSearchMode::Tool] {
        assert_eq!(
            turn_params(&controls, mode),
            TurnParams::Explicit(sent.clone()),
            "{mode:?}"
        );
    }
    sent.insert("web_search_context_size".to_owned(), text("medium"));
    assert_eq!(
        turn_params(&controls, WebSearchMode::Builtin),
        TurnParams::Explicit(sent)
    );
    Ok(())
}
