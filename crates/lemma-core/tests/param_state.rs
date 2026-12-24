//! Parameter states as web clients keep them in `localStorage`.

use std::collections::HashMap;

use lemma_core::ParamState;
use serde_json::Value;

#[test]
fn stored_session_choices_read_and_write_unchanged() -> Result<(), serde_json::Error> {
    let stored = r#"{
        "stream": {"kind":"bool","on":true,"value":false},
        "reasoning_effort": {"kind":"choice","on":true,"value":"high"},
        "seed": {"kind":"int","on":true,"value":-42},
        "temperature": {"kind":"float","on":false,"value":0.7},
        "stop": {"kind":"list","on":true,"value":["END",""]}
    }"#;

    let states: HashMap<String, ParamState> = serde_json::from_str(stored)?;

    let expected = [
        (
            "stream",
            ParamState::Bool {
                on: true,
                value: false,
            },
        ),
        (
            "reasoning_effort",
            ParamState::Choice {
                on: true,
                value: "high".to_owned(),
            },
        ),
        (
            "seed",
            ParamState::Int {
                on: true,
                value: -42,
            },
        ),
        (
            "temperature",
            ParamState::Float {
                on: false,
                value: 0.7,
            },
        ),
        (
            "stop",
            ParamState::List {
                on: true,
                value: vec!["END".to_owned(), String::new()],
            },
        ),
    ];
    assert_eq!(
        states,
        expected
            .map(|(key, state)| (key.to_owned(), state))
            .into_iter()
            .collect()
    );
    assert_eq!(
        serde_json::to_value(&states)?,
        serde_json::from_str::<Value>(stored)?
    );
    Ok(())
}

#[test]
fn a_float_state_reads_the_integer_javascript_writes_for_a_whole_number()
-> Result<(), serde_json::Error> {
    assert_eq!(
        serde_json::from_str::<ParamState>(r#"{"kind":"float","on":true,"value":1}"#)?,
        ParamState::Float {
            on: true,
            value: 1.0
        }
    );
    Ok(())
}
