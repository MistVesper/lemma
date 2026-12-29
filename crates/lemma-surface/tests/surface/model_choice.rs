use lemma_core::wire::{Message, Model, Provider, ProviderEndpoint};
use lemma_core::{ModelCapabilities, parse_endpoint_id};
use lemma_surface::{ModelChoice, pick_model};

use crate::host::Host;
use crate::messages::{ENDPOINT, answer, step_started, user};

fn model(id: &str, enabled: bool) -> Model {
    Model {
        id: id.to_owned(),
        name: id.to_owned(),
        enabled,
        context_window: Some(1),
        vendor: String::new(),
        release_date: String::new(),
        capabilities: ModelCapabilities::default(),
        params: Vec::new(),
    }
}

fn endpoint(id: &str, enabled: bool, models: Vec<Model>) -> ProviderEndpoint {
    let Some((_, api_format)) = parse_endpoint_id(id) else {
        panic!("{id}");
    };
    ProviderEndpoint {
        id: id.to_owned(),
        api_format,
        enabled,
        base_url: String::new(),
        api_path: String::new(),
        api_key: String::new(),
        models,
    }
}

fn provider(id: &str, endpoints: Vec<ProviderEndpoint>) -> Provider {
    Provider {
        id: id.to_owned(),
        name: id.to_owned(),
        builtin: false,
        resettable: false,
        endpoints,
    }
}

fn choice(endpoint_id: &str, model: &str) -> ModelChoice {
    ModelChoice {
        endpoint_id: endpoint_id.to_owned(),
        model: model.to_owned(),
    }
}

#[test]
fn the_last_used_model_wins_over_the_stored_and_the_first_one() {
    let providers = [
        provider(
            "p1",
            vec![
                endpoint("p1:openai-responses", false, vec![model("m", true)]),
                endpoint(
                    "p1:openai-chat-completions",
                    true,
                    vec![model("hidden", false), model("m", true)],
                ),
            ],
        ),
        provider(
            "p2",
            vec![endpoint(
                "p2:anthropic-messages",
                true,
                vec![model("used", true), model("stored", true)],
            )],
        ),
    ];
    let used = choice("p2:anthropic-messages", "used");
    let stored = choice("p2:anthropic-messages", "stored");
    let first = choice("p1:openai-chat-completions", "m");
    let hidden = choice("p1:openai-chat-completions", "hidden");
    let off = choice("p1:openai-responses", "m");
    let gone = choice("p2:anthropic-messages", "gone");
    let provider_only = choice("p2", "used");

    for (last_used, saved, expected) in [
        (Some(&used), Some(&stored), &used),
        (None, Some(&stored), &stored),
        (Some(&hidden), Some(&stored), &stored),
        (Some(&off), Some(&stored), &stored),
        (Some(&gone), Some(&off), &first),
        (Some(&provider_only), None, &first),
        (None, None, &first),
    ] {
        assert_eq!(
            pick_model(&providers, last_used, saved).as_ref(),
            Some(expected),
            "{last_used:?} {saved:?}"
        );
    }
}

#[test]
fn nothing_is_picked_when_no_endpoint_offers_a_model() {
    let providers = [provider(
        "p1",
        vec![
            endpoint("p1:openai-responses", false, vec![model("m", true)]),
            endpoint("p1:anthropic-messages", true, vec![model("hidden", false)]),
        ],
    )];

    assert_eq!(
        pick_model(&providers, None, Some(&choice("p1:openai-responses", "m"))),
        None
    );
}

#[test]
fn the_last_model_is_the_latest_one_named_on_the_active_path() {
    let by = |id: &str, parent_id: &str, model: Option<&str>| Message {
        model: model.map(str::to_owned),
        ..answer(id, parent_id, "r")
    };
    let mut host = Host::running(
        vec![
            user("u1", None, "q1"),
            by("a1", "u1", Some("older")),
            user("u2", Some("a1"), "q2"),
            by("b2", "u2", Some("off path")),
            by("a2", "u2", None),
            user("u3", Some("a2"), "q3"),
        ],
        "u3",
    );
    assert_eq!(host.status().last_model, Some(choice(ENDPOINT, "older")));
    let (ticket, _) = host.watch();

    host.frame(ticket, vec![step_started("a3", "u3")]);

    assert_eq!(host.status().last_model, Some(choice(ENDPOINT, "m1")));
}
