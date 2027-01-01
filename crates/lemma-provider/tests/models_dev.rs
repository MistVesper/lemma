//! The models.dev model registry read from the document it publishes.

mod common;

use std::error::Error;
use std::sync::Arc;

use lemma_core::{Failure, FailureReason};
use lemma_provider::{
    ModelRegistry, RegistryBudget, RegistryModel, RegistryReasoning, fetch_catalog,
};
use serde_json::{Value, json};

use crate::common::FakeNetwork;

async fn fetch(registry: &Value) -> Result<Arc<ModelRegistry>, String> {
    let network = FakeNetwork::serving(&registry.to_string());
    let fetched = fetch_catalog(&network.transport()).await;
    fetched
        .map(|catalog| catalog.registry)
        .map_err(|failure| failure.detail)
}

/// The entry of `model` in a registry whose only provider serves that model.
async fn fetch_model(model: Value) -> Result<RegistryModel, Box<dyn Error>> {
    let registry = fetch(&json!({ "p": { "models": { "m": model } } })).await?;
    Ok(registry
        .find("", "m")
        .ok_or("the model is missing")?
        .clone())
}

fn window(tokens: u32) -> Value {
    json!({ "limit": { "context": tokens } })
}

#[tokio::test]
async fn the_download_names_its_client_and_scopes_models_to_their_api_hosts()
-> Result<(), Box<dyn Error>> {
    let at = |context: u32, api: &str, base_url: &str| json!({ "limit": { "context": context }, "api": { api: { "base_url": base_url } } });
    let network = FakeNetwork::serving(
        &json!({
            "openai": { "name": "OpenAI", "models": {
                "m": at(1_050_000, "responses", "https://api.openai.com/v1"),
            } },
            "anthropic": { "models": {
                "m": at(200_000, "messages", "https://api.anthropic.com/v1"),
            } },
            "google": { "models": {
                "m": at(1_048_576, "generate-content", "https://generativelanguage.googleapis.com/v1beta"),
            } },
            "deepseek": { "models": {
                "m": at(128_000, "chat-completions", "https://api.deepseek.com"),
                "other": at(64_000, "chat-completions", "https://api.deepseek.com/beta"),
            } },
            "speech": { "models": {
                "m": at(8_000, "speech", "https://speech.example.com"),
            } },
        })
        .to_string(),
    );

    let fetched = fetch_catalog(&network.transport()).await;
    let registry = fetched.map_err(|failure| failure.detail)?.registry;

    let sent = network.sent();
    assert_eq!(sent.len(), 1, "one download: {sent:?}");
    assert_eq!(sent[0].url, "https://models.dev/experimental/v2.0/api.json");
    assert!(
        sent[0].headers.contains(&(
            "User-Agent".to_owned(),
            format!("lemma/{}", env!("CARGO_PKG_VERSION")),
        )),
        "user agent: {:?}",
        sent[0].headers
    );
    for (base_url, expected) in [
        ("https://api.openai.com/v1", 1_050_000),
        ("https://api.anthropic.com", 200_000),
        ("https://generativelanguage.googleapis.com", 1_048_576),
        ("https://api.deepseek.com/anthropic", 128_000),
        ("https://speech.example.com", 1_050_000),
    ] {
        let found = registry.find(base_url, "m").and_then(|m| m.context_window);
        assert_eq!(found, Some(expected), "{base_url}");
    }
    let urls: Vec<_> = registry
        .providers
        .iter()
        .map(|provider| provider.api_urls.as_slice())
        .collect();
    assert_eq!(
        urls,
        [
            ["https://api.anthropic.com/v1"].as_slice(),
            &["https://api.deepseek.com"],
            &["https://generativelanguage.googleapis.com/v1beta"],
            &["https://api.openai.com/v1"],
            &[],
        ],
        "one URL per host of an API Lemma speaks, providers ordered by id"
    );
    Ok(())
}

#[tokio::test]
async fn a_model_carries_its_limits_modalities_and_reasoning_controls() -> Result<(), Box<dyn Error>>
{
    let deepseek = fetch_model(json!({
        "id": "deepseek-flash",
        "type": "chat",
        "family": "deepseek-flash",
        "release_date": "2026-12-14",
        "modalities": { "input": ["text", "image/jpeg", "image/png"], "output": ["text"] },
        "capabilities": {
            "tools": { "supported": true },
            "reasoning": {
                "supported": true,
                "default": { "type": "effort", "value": "high" },
                "toggle": true,
                "effort": ["low", "high", "max"],
            },
            "cache": { "implicit": true },
        },
        "limit": { "context": 1_048_576, "output": 393_216 },
        "api": {
            "chat-completions": {
                "base_url": "https://api.deepseek.com",
                "compatibility": {
                    "reasoning_field": "reasoning_content",
                    "max_tokens_field": "max_tokens",
                },
            },
            "messages": { "base_url": "https://api.deepseek.com/anthropic/v1" },
        },
        "recommended_api": "chat-completions",
    }))
    .await?;

    assert_eq!(
        deepseek,
        RegistryModel {
            context_window: Some(1_048_576),
            max_output_tokens: Some(393_216),
            tool_call: Some(true),
            image_input: true,
            release_date: Some("2026-12-14".to_owned()),
            family: Some("deepseek-flash".to_owned()),
            reasoning: Some(RegistryReasoning {
                toggle: true,
                efforts: ["low", "high", "max"].map(str::to_owned).into(),
                budget: None,
            }),
            reasoning_field: Some("reasoning_content".to_owned()),
            ..RegistryModel::default()
        }
    );

    let embedding = fetch_model(json!({
        "modalities": { "input": ["audio/wav", "video/mp4", "application/pdf"] },
        "capabilities": {
            "tools": { "supported": false },
            "reasoning": { "supported": false, "effort": ["low"] },
        },
    }))
    .await?;
    assert_eq!(
        embedding,
        RegistryModel {
            tool_call: Some(false),
            audio_input: true,
            video_input: true,
            file_input: true,
            ..RegistryModel::default()
        },
        "a model that does not reason has no controls"
    );
    Ok(())
}

#[tokio::test]
async fn reasoning_is_read_from_nested_and_flat_metadata() -> Result<(), Box<dyn Error>> {
    let budget = |min, max| {
        Some(RegistryReasoning {
            budget: Some(RegistryBudget { min, max }),
            ..RegistryReasoning::default()
        })
    };
    for (model, reasoning, field) in [
        (
            json!({ "capabilities": { "reasoning": { "budget": { "min": 1024 } } } }),
            budget(Some(1024), None),
            None,
        ),
        (
            json!({ "capabilities": { "reasoning": { "supported": true, "budget": {} } } }),
            budget(None, None),
            None,
        ),
        (
            json!({ "capabilities": { "reasoning": {
                "supported": true, "interleaved": { "field": "reasoning_details" }
            } } }),
            Some(RegistryReasoning::default()),
            Some("reasoning_details"),
        ),
        (
            json!({ "reasoning": true, "interleaved": { "field": "reasoning_content" } }),
            Some(RegistryReasoning::default()),
            Some("reasoning_content"),
        ),
        (
            json!({ "reasoning": false, "interleaved": true }),
            None,
            None,
        ),
        (json!({ "capabilities": { "reasoning": {} } }), None, None),
    ] {
        let read = fetch_model(model.clone()).await?;
        assert_eq!(read.reasoning, reasoning, "{model}");
        assert_eq!(read.reasoning_field.as_deref(), field, "{model}");
    }
    let flat = json!({ "tool_call": false, "modalities": { "input": ["text", "image", "pdf"] } });
    let read = fetch_model(flat).await?;
    assert_eq!(read.tool_call, Some(false));
    assert!(read.image_input && read.file_input && !read.audio_input);
    Ok(())
}

#[tokio::test]
async fn a_malformed_value_drops_neither_its_model_nor_its_provider() -> Result<(), Box<dyn Error>>
{
    let registry = fetch(&json!({
        "broken-provider": "not an object",
        "null-models": { "models": null },
        "scalar-models": { "models": 5 },
        "empty-models": { "models": {} },
        "mixed": {
            "models": {
                "good": window(100_000),
                "string-entry": "nope",
                "null-entry": null,
                "bad-limit": { "limit": 5, "release_date": "2026-01-01" },
                "string-context": { "limit": { "context": "100000", "output": 8192 } },
                "float-context": { "limit": { "context": 1.5 } },
                "negative-context": { "limit": { "context": -1 } },
                "oversized-context": { "limit": { "context": 4_294_967_296_u64 } },
                "zero-context": window(0),
                "bad-capabilities": {
                    "limit": { "context": 64_000 },
                    "capabilities": {
                        "tools": true,
                        "reasoning": { "supported": "yes", "toggle": true, "effort": "high" },
                    },
                    "modalities": { "input": "image" },
                    "api": { "chat-completions": 7, "messages": { "base_url": null } },
                },
            },
        },
    }))
    .await?;

    assert_eq!(registry.providers.len(), 1, "{registry:?}");
    let models = &registry.providers[0].models;
    let windows: Vec<_> = models
        .iter()
        .map(|(id, model)| (id.as_str(), model.context_window))
        .collect();
    assert_eq!(
        windows,
        [
            ("bad-capabilities", Some(64_000)),
            ("bad-limit", None),
            ("float-context", None),
            ("good", Some(100_000)),
            ("negative-context", None),
            ("oversized-context", None),
            ("string-context", None),
            ("zero-context", None),
        ]
    );
    assert_eq!(
        models["bad-limit"].release_date.as_deref(),
        Some("2026-01-01")
    );
    assert_eq!(models["string-context"].max_output_tokens, Some(8192));
    assert_eq!(
        models["bad-capabilities"].reasoning,
        Some(RegistryReasoning {
            toggle: true,
            ..RegistryReasoning::default()
        })
    );
    Ok(())
}

#[tokio::test]
async fn a_registry_without_a_usable_provider_fails_the_fetch() {
    for body in ["{}", r#"{ "broken-provider": "not an object" }"#] {
        let network = FakeNetwork::serving(body);

        let Err(failure) = fetch_catalog(&network.transport()).await else {
            panic!("{body} must fail the fetch");
        };

        assert!(
            failure
                .detail
                .contains("models.dev registry has no usable provider"),
            "unexpected error for {body}: {}",
            failure.detail
        );
    }
}

#[tokio::test]
async fn a_body_that_is_not_the_registry_fails_the_fetch() {
    for body in [
        "<html>rate limited</html>",
        "[{ \"api\": \"https://api.example.com\" }]",
    ] {
        let network = FakeNetwork::serving(body);

        let Err(failure) = fetch_catalog(&network.transport()).await else {
            panic!("{body} must fail the fetch");
        };

        assert!(
            failure.detail.contains("bad models.dev registry"),
            "unexpected error for {body}: {}",
            failure.detail
        );
    }
}

#[tokio::test]
async fn a_failed_download_is_an_upstream_failure_without_a_second_request() {
    let refusing = FakeNetwork::refusing(503, "down");
    let oversized = FakeNetwork::serving(&"x".repeat(32 * 1024 * 1024 + 1));

    for (network, detail) in [
        (refusing.clone(), "upstream 503: down"),
        (oversized, "response exceeds 33554432-byte limit"),
    ] {
        let Err(failure) = fetch_catalog(&network.transport()).await else {
            panic!("{detail} must fail the fetch");
        };

        assert_eq!(
            failure,
            Failure::new(FailureReason::ProviderFailure, detail.to_owned()),
        );
    }
    assert_eq!(
        refusing.sent().len(),
        1,
        "no other registry version is tried"
    );
}
