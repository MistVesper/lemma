//! Context window lookup across the providers models.dev lists.

use lemma_core::{ContextWindowRegistry, RegistryProvider};

fn provider(api_url: &str, windows: &[(&str, u32)]) -> RegistryProvider {
    RegistryProvider {
        api_url: api_url.to_owned(),
        context_windows: windows
            .iter()
            .map(|(id, window)| ((*id).to_owned(), *window))
            .collect(),
    }
}

fn registry(providers: Vec<RegistryProvider>) -> ContextWindowRegistry {
    ContextWindowRegistry { providers }
}

#[test]
fn a_provider_on_the_same_host_wins_over_every_other_provider() {
    let registry = registry(vec![
        provider("https://api.deepseek.com", &[("m", 64_000)]),
        provider("https://other.example", &[("m", 128_000)]),
        provider("https://third.example", &[("m", 128_000)]),
        provider("", &[("m", 200_000)]),
    ]);

    assert_eq!(
        registry.context_window("https://api.deepseek.com/anthropic", "m"),
        Some(64_000),
        "the host-scoped provider decides"
    );
}

#[test]
fn a_model_no_host_match_lists_falls_back_to_the_most_frequent_window() {
    let registry = registry(vec![
        provider("https://first.example", &[("m", 128_000)]),
        provider("https://second.example", &[("m", 128_000)]),
        provider("https://third.example", &[("m", 64_000)]),
        provider("https://api.example.com", &[("other", 32_000)]),
    ]);

    assert_eq!(
        registry.context_window("https://api.example.com/v1", "m"),
        Some(128_000),
        "the host-matching provider lists no window for the model"
    );
    assert_eq!(
        registry.context_window("", "m"),
        Some(128_000),
        "a base URL without a host still reads the global scope"
    );
}

#[test]
fn a_tie_between_equally_frequent_windows_takes_the_larger_one() {
    let scoped = registry(vec![
        provider("https://api.example.com", &[("m", 100_000)]),
        provider("https://API.EXAMPLE.COM/v1", &[("m", 200_000)]),
        provider("https://elsewhere.example", &[("m", 300_000)]),
    ]);
    let global = registry(vec![
        provider("https://first.example", &[("m", 300_000)]),
        provider("https://second.example", &[("m", 100_000)]),
    ]);

    assert_eq!(
        scoped.context_window("https://api.example.com/v1", "m"),
        Some(200_000),
        "host scope tie"
    );
    assert_eq!(
        global.context_window("https://api.example.com/v1", "m"),
        Some(300_000),
        "global scope tie"
    );
}

#[test]
fn a_model_no_provider_lists_has_no_window() {
    let registry = registry(vec![provider("https://api.example.com", &[("m", 100_000)])]);

    assert_eq!(
        registry.context_window("https://api.example.com/v1", "unknown"),
        None
    );
}

#[test]
fn the_host_scope_ignores_case_path_and_userinfo_and_keeps_the_port() {
    let registry = registry(vec![
        provider("https://api.example.com", &[("m", 100_000)]),
        provider("https://api.example.com:8443", &[("m", 200_000)]),
    ]);

    assert_eq!(
        registry.context_window("https://API.Example.COM/v1/chat?x=1", "m"),
        Some(100_000),
        "case and path are ignored"
    );
    assert_eq!(
        registry.context_window("https://user:secret@api.example.com/v1", "m"),
        Some(100_000),
        "userinfo is ignored"
    );
    assert_eq!(
        registry.context_window("https://api.example.com:8443/v1", "m"),
        Some(200_000),
        "the port is part of the host"
    );
}
