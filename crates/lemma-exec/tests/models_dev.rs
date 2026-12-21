//! The models.dev context window registry fetched through `HttpConnector`.

mod common;

use std::error::Error;

use lemma_core::{Connector, failure};
use lemma_exec::adapter::HttpConnector;
use lemma_proto::lemma::v1::unavailable;
use serde_json::json;

use crate::common::ScriptedTransport;

fn connector(text: &str) -> (HttpConnector<ScriptedTransport>, ScriptedTransport) {
    let transport = ScriptedTransport {
        text: text.to_owned(),
        ..ScriptedTransport::default()
    };
    (HttpConnector::new(transport.clone()), transport)
}

#[tokio::test]
async fn the_registry_download_names_its_client_and_maps_first_party_urls()
-> Result<(), Box<dyn Error>> {
    let (connector, transport) = connector(
        &json!({
            "openai": {
                "name": "OpenAI",
                "models": { "gpt-5.4": { "limit": { "context": 1050000, "output": 128000 } } },
            },
            "anthropic": { "models": { "claude": { "limit": { "context": 200000 } } } },
            "google": { "models": { "gemini": { "limit": { "context": 1048576 } } } },
            "deepseek": {
                "api": "https://api.deepseek.com",
                "models": { "deepseek-chat": { "limit": { "context": 128000 } } },
            },
            "self-hosted": { "models": { "local": { "limit": { "context": 64000 } } } },
        })
        .to_string(),
    );

    let registry = connector.fetch_context_windows().await?;

    let sent = transport.sent();
    assert_eq!(sent.len(), 1, "one download: {sent:?}");
    assert_eq!(sent[0].url, "https://models.dev/api.json");
    assert!(
        sent[0].headers.contains(&(
            "User-Agent".to_owned(),
            format!("lemma/{}", env!("CARGO_PKG_VERSION")),
        )),
        "user agent: {:?}",
        sent[0].headers
    );
    let api_url = |model: &str| {
        registry
            .providers
            .iter()
            .find(|provider| provider.context_windows.contains_key(model))
            .map(|provider| provider.api_url.as_str())
    };
    assert_eq!(api_url("gpt-5.4"), Some("https://api.openai.com/v1"));
    assert_eq!(api_url("claude"), Some("https://api.anthropic.com"));
    assert_eq!(
        api_url("gemini"),
        Some("https://generativelanguage.googleapis.com")
    );
    assert_eq!(api_url("deepseek-chat"), Some("https://api.deepseek.com"));
    assert_eq!(api_url("local"), Some(""));
    assert_eq!(
        registry.context_window("https://api.deepseek.com/anthropic", "deepseek-chat"),
        Some(128_000)
    );
    assert_eq!(
        registry.context_window("https://api.openai.com/v1", "gpt-5.4"),
        Some(1_050_000)
    );
    assert_eq!(
        registry.context_window("https://api.openai.com/v1", "local"),
        Some(64_000),
        "a provider without an API URL feeds the global scope"
    );
    Ok(())
}

#[tokio::test]
async fn models_without_a_usable_context_window_are_skipped() -> Result<(), Box<dyn Error>> {
    let (connector, _) = connector(
        &json!({
            "p": {
                "api": "https://api.example.com",
                "models": {
                    "bare": {},
                    "no-limit": { "name": "No limit" },
                    "no-context": { "limit": { "output": 8192 } },
                    "zero": { "limit": { "context": 0 } },
                    "oversized": { "limit": { "context": 4294967296u64 } },
                    "usable": { "limit": { "context": 100000 } },
                },
            },
        })
        .to_string(),
    );

    let registry = connector.fetch_context_windows().await?;

    let Some(provider) = registry.providers.first() else {
        panic!("no provider parsed from the registry");
    };
    assert_eq!(provider.context_windows.len(), 1, "{provider:?}");
    assert_eq!(provider.context_windows.get("usable"), Some(&100_000));
    Ok(())
}

#[tokio::test]
async fn malformed_entries_are_skipped_one_by_one() -> Result<(), Box<dyn Error>> {
    let (connector, _) = connector(
        &json!({
            "broken-provider": "not an object",
            "null-models": { "api": "https://null.example", "models": null },
            "scalar-models": { "api": "https://scalar.example", "models": 5 },
            "mixed": {
                "api": "https://api.example.com",
                "models": {
                    "good": { "limit": { "context": 100000 } },
                    "string-entry": "nope",
                    "null-entry": null,
                    "bad-limit": { "limit": 5 },
                    "null-limit": { "limit": null },
                    "absent-limit": { "name": "No limit" },
                    "string-context": { "limit": { "context": "100000" } },
                    "float-context": { "limit": { "context": 1.5 } },
                    "negative-context": { "limit": { "context": -1 } },
                    "null-context": { "limit": { "context": null } },
                },
            },
        })
        .to_string(),
    );

    let registry = connector.fetch_context_windows().await?;

    let mut ids: Vec<&str> = registry
        .providers
        .iter()
        .filter_map(|provider| provider.api_url.strip_prefix("https://"))
        .collect();
    ids.sort_unstable();
    assert_eq!(
        ids,
        ["api.example.com", "null.example"],
        "an unusable provider entry is dropped: {:?}",
        registry.providers
    );
    let mixed = registry
        .providers
        .iter()
        .find(|provider| provider.api_url == "https://api.example.com")
        .ok_or("the mixed provider is missing")?;
    assert_eq!(mixed.context_windows.len(), 1, "{mixed:?}");
    assert_eq!(mixed.context_windows.get("good"), Some(&100_000));
    assert_eq!(
        registry.context_window("https://api.example.com/v1", "good"),
        Some(100_000)
    );
    assert_eq!(
        registry.context_window("https://api.example.com/v1", "bad-limit"),
        None,
        "an unusable model entry contributes no window"
    );
    Ok(())
}

#[tokio::test]
async fn a_registry_without_a_usable_provider_fails_the_fetch() {
    for body in ["{}", r#"{ "broken-provider": "not an object" }"#] {
        let (connector, _) = connector(body);

        let Err(error) = connector.fetch_context_windows().await else {
            panic!("{body} must fail the fetch");
        };

        assert!(
            error
                .failure
                .detail
                .contains("models.dev registry has no usable provider"),
            "unexpected error for {body}: {}",
            error.failure.detail
        );
    }
}

#[tokio::test]
async fn a_body_that_is_not_the_registry_fails_the_fetch() {
    for body in [
        "<html>rate limited</html>",
        "[{ \"api\": \"https://api.example.com\" }]",
    ] {
        let (connector, _) = connector(body);

        let Err(error) = connector.fetch_context_windows().await else {
            panic!("{body} must fail the fetch");
        };

        assert!(
            error.failure.detail.contains("bad models.dev registry"),
            "unexpected error for {body}: {}",
            error.failure.detail
        );
    }
}

#[tokio::test]
async fn a_failed_download_is_an_upstream_failure() {
    let refused = HttpConnector::new(ScriptedTransport::upstream(503, "down"));
    let oversized = connector(&"x".repeat(32 * 1024 * 1024 + 1)).0;

    for (connector, detail) in [
        (refused, "upstream 503: down"),
        (oversized, "response exceeds 33554432-byte limit"),
    ] {
        let Err(error) = connector.fetch_context_windows().await else {
            panic!("{detail} must fail the fetch");
        };

        assert_eq!(
            error.failure,
            failure::unavailable(unavailable::Reason::ProviderFailure, detail.to_owned()),
        );
    }
}
