//! Provider flows against `providers.json` in a temporary data directory.

mod common;

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::path::PathBuf;
use std::{env, fs, io};

use futures::future;
use lemma_ai::{BuiltinWebSearchWire, LlmClient, ModelRequest};
use lemma_core::{
    ApiFormat, CapabilityKey, Failure, FailureReason, Field, FieldRule, FieldViolation,
    ModelChoice, ParamDomain, ParamSpec, ParamValue, TurnParams, WebSearchMode, format_endpoint_id,
    new_model_defaults, validate_and_normalize_params,
};
use lemma_provider::{
    CreateProviderInput, ModelRegistry, ProviderEndpointView, ProviderError, ProviderModel,
    ProviderService, ProviderView, RegistryBudget, RegistryModel, RegistryProvider,
    RegistryReasoning, UpdateEndpointInput,
};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::common::FakeNetwork;

/// A registry whose only provider serves `models` on `api_url`.
fn registry(api_url: &str, models: &[(&str, RegistryModel)]) -> ModelRegistry {
    ModelRegistry {
        providers: vec![RegistryProvider {
            api_urls: vec![api_url.to_owned()],
            models: models
                .iter()
                .map(|(id, model)| ((*id).to_owned(), model.clone()))
                .collect::<BTreeMap<_, _>>(),
        }],
    }
}

fn deepseek_registry() -> ModelRegistry {
    let model = RegistryModel {
        context_window: Some(128_000),
        ..RegistryModel::default()
    };
    registry("https://api.deepseek.com", &[("deepseek-chat", model)])
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> io::Result<Self> {
        let dir = env::temp_dir().join(format!("lemma-providers-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn file(&self) -> PathBuf {
        self.0.join("providers.json")
    }

    /// Occupying this path with a directory makes every write fail.
    fn staged(&self) -> PathBuf {
        self.0.join("providers.json.tmp")
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn service(dir: &TempDir) -> Result<ProviderService, ProviderError> {
    service_over(dir, &FakeNetwork::offline())
}

fn service_over(dir: &TempDir, network: &FakeNetwork) -> Result<ProviderService, ProviderError> {
    let client = LlmClient::new(network.transport());
    ProviderService::open(&dir.0, client, network.transport())
}

/// The URL and API key of the last request `network` received.
fn last_endpoint(network: &FakeNetwork) -> Option<(String, String)> {
    let mut sent = network.sent().pop()?;
    let is_key = |name: &str| matches!(name, "authorization" | "x-api-key");
    let (_, key) = sent.headers.pop().filter(|(name, _)| is_key(name))?;
    Some((sent.url, key))
}

/// An enabled model with the defaults of its format.
fn provider_model(id: &str) -> ProviderModel {
    let (capabilities, params) = new_model_defaults(ApiFormat::OpenAiChatCompletions);
    ProviderModel {
        id: id.to_owned(),
        name: id.to_owned(),
        enabled: true,
        context_window: Some(128_000),
        vendor: String::new(),
        release_date: String::new(),
        capabilities,
        params,
    }
}

fn models(ids: &[&str]) -> Vec<ProviderModel> {
    ids.iter().copied().map(provider_model).collect()
}

fn violations(error: Option<ProviderError>) -> Vec<FieldViolation> {
    let Some(ProviderError::Invalid(violations)) = error else {
        panic!("not an invalid provider input");
    };
    violations
}

fn custom_views(views: &[ProviderView]) -> Vec<&ProviderView> {
    views.iter().filter(|view| !view.builtin).collect()
}

fn find<'views>(views: &'views [ProviderView], id: &str) -> Option<&'views ProviderView> {
    views.iter().find(|view| view.id == id)
}

fn find_endpoint(view: &ProviderView, api_format: ApiFormat) -> Option<&ProviderEndpointView> {
    view.endpoints
        .iter()
        .find(|endpoint| endpoint.api_format == api_format)
}

fn formats(view: &ProviderView) -> Vec<ApiFormat> {
    view.endpoints
        .iter()
        .map(|endpoint| endpoint.api_format)
        .collect()
}

/// The endpoint of the providers [`new_provider`] creates.
const MAIN: &str = "main:openai-chat-completions";

fn new_provider(id: &str) -> CreateProviderInput {
    CreateProviderInput {
        api_format: ApiFormat::OpenAiChatCompletions,
        id: id.to_owned(),
        name: "Main".to_owned(),
        base_url: "https://api.example.com/v1/".to_owned(),
        api_key: "sk-original".to_owned(),
        api_path: "/chat".to_owned(),
        models: models(&["model-a"]),
    }
}

#[tokio::test]
async fn an_id_is_unique_among_built_in_and_custom_providers() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;

    let built_in = providers.create(new_provider("openai")).await;
    assert!(!dir.file().exists(), "a rejected create stores nothing");
    providers.create(new_provider("main")).await?;
    let duplicate = providers.create(new_provider("main")).await;
    let other = providers.create(new_provider("backup")).await;

    assert!(
        matches!(built_in, Err(ProviderError::IdentifierTaken)),
        "id of an unchanged built-in provider: {built_in:?}"
    );
    assert!(
        matches!(duplicate, Err(ProviderError::IdentifierTaken)),
        "duplicate custom id: {duplicate:?}"
    );
    assert!(other.is_ok(), "other id: {other:?}");
    Ok(())
}

#[tokio::test]
async fn an_endpoint_update_changes_only_the_given_fields() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let network = FakeNetwork::offline();
    let providers = service_over(&dir, &network)?;
    let before = providers.create(new_provider("main")).await?.endpoints;
    let update = async |input| -> Result<ProviderEndpointView, ProviderError> {
        let mut updated = providers.update_endpoint(MAIN, input).await?;
        Ok(updated.endpoints.remove(0))
    };

    let toggled = update(UpdateEndpointInput {
        enabled: Some(false),
        models: Some(models(&["model-b"])),
        ..Default::default()
    })
    .await?;
    let rekeyed = update(UpdateEndpointInput {
        api_key: Some("sk-replaced".to_owned()),
        ..Default::default()
    })
    .await?;
    let moved = update(UpdateEndpointInput {
        base_url: Some(" https://next.example.com/v2/ ".to_owned()),
        api_path: Some(" /v2/chat ".to_owned()),
        ..Default::default()
    })
    .await?;
    let untouched = update(UpdateEndpointInput::default()).await?;
    let bound = providers
        .bind(MAIN, "model-b", WebSearchMode::Tool, &TurnParams::default())
        .await?
        .adapter;

    assert_eq!(
        toggled,
        ProviderEndpointView {
            enabled: false,
            models: models(&["model-b"]),
            ..before[0].clone()
        }
    );
    assert_eq!(
        rekeyed,
        ProviderEndpointView {
            api_key: "sk-replaced".to_owned(),
            ..toggled
        }
    );
    let refused = bound.stream(ModelRequest::default()).await;
    assert!(refused.is_err(), "the network generates nothing");
    assert_eq!(
        last_endpoint(&network),
        Some((
            "https://next.example.com/v2/v2/chat".to_owned(),
            "Bearer sk-replaced".to_owned()
        )),
        "endpoint the adapter opens"
    );
    assert_eq!(
        moved,
        ProviderEndpointView {
            base_url: "https://next.example.com/v2".to_owned(),
            api_path: "/v2/chat".to_owned(),
            ..rekeyed
        },
        "trimmed address"
    );
    assert_eq!(untouched, moved, "an empty update changes nothing");
    Ok(())
}

#[tokio::test]
async fn an_id_that_names_nothing_is_not_found() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.create(new_provider("main")).await?;

    for endpoint_id in [
        "main",
        "main:",
        "main:bogus",
        "main:openai-responses",
        "main:openai-chat-completions:",
        "missing:openai-responses",
        "glm:anthropic-messages",
    ] {
        let updated = providers
            .update_endpoint(endpoint_id, UpdateEndpointInput::default())
            .await;
        let removed = providers.remove_endpoint(endpoint_id).await;
        let fetched = providers.fetch_models(endpoint_id).await;
        let checked = providers.check(endpoint_id, "model-a").await;
        let bound = providers
            .bind(
                endpoint_id,
                "model-a",
                WebSearchMode::Off,
                &TurnParams::default(),
            )
            .await;
        for (call, error) in [
            ("update", updated.err()),
            ("remove", removed.err()),
            ("fetch", fetched.err()),
            ("check", checked.err()),
            ("bind", bound.err()),
        ] {
            assert!(
                matches!(error, Some(ProviderError::NotFound)),
                "{call} {endpoint_id}: {error:?}"
            );
        }
    }
    for (call, error) in [
        (
            "rename",
            providers.update_provider("missing", "x").await.err(),
        ),
        ("reset", providers.reset("missing").await.err()),
        ("reset custom", providers.reset("main").await.err()),
        ("delete", providers.delete("missing").await.err()),
        ("delete built-in", providers.delete("openai").await.err()),
    ] {
        assert!(
            matches!(error, Some(ProviderError::NotFound)),
            "{call}: {error:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn delete_removes_only_the_target_custom_provider() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let doomed = providers.create(new_provider("main")).await?;
    let kept = providers.create(new_provider("backup")).await?;

    providers.delete(&doomed.id).await?;
    let again = providers.delete(&doomed.id).await;
    let listed = providers.list().await;

    let remaining = custom_views(&listed);
    assert!(
        matches!(again, Err(ProviderError::NotFound)),
        "second delete: {again:?}"
    );
    assert_eq!(remaining.len(), 1, "remaining custom providers");
    assert_eq!(remaining[0].id, kept.id, "kept provider survives");
    Ok(())
}

#[tokio::test]
async fn create_validates_ids_and_http_base_urls() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;

    for (id, rule) in [
        ("", FieldRule::Required),
        ("  ", FieldRule::Required),
        ("主要", FieldRule::Malformed),
        ("main\u{7}", FieldRule::Malformed),
        ("Main", FieldRule::Malformed),
        ("my relay", FieldRule::Malformed),
        (" main ", FieldRule::Malformed),
        ("main:openai-responses", FieldRule::Malformed),
        ("a/b", FieldRule::Malformed),
        ("main~", FieldRule::Malformed),
    ] {
        let rejected = providers.create(new_provider(id)).await;
        assert_eq!(
            violations(rejected.err()),
            vec![FieldViolation::new(Field::ProviderIdentifier, rule)],
            "id {id:?}"
        );
    }
    let no_base_url = providers
        .create(CreateProviderInput {
            base_url: " / ".to_owned(),
            ..new_provider("main")
        })
        .await;
    for bad_url in [
        "ftp://files.example.com",
        "api.example.com",
        " https:// ",
        "https://api.example.com/v1 beta",
        "HTTPS://api.example.com",
        "https:///",
    ] {
        let res = providers
            .create(CreateProviderInput {
                base_url: bad_url.to_owned(),
                ..new_provider("bad")
            })
            .await;
        assert_eq!(
            violations(res.err()),
            vec![FieldViolation::new(
                Field::ProviderBaseUrl,
                FieldRule::Malformed
            )],
            "base URL {bad_url}"
        );
    }
    let plain = providers
        .create(CreateProviderInput {
            name: " ".to_owned(),
            api_key: String::new(),
            base_url: " http://localhost:11434/ ".to_owned(),
            ..new_provider("my_relay-2.0")
        })
        .await?;

    assert_eq!(
        violations(no_base_url.err()),
        vec![FieldViolation::new(
            Field::ProviderBaseUrl,
            FieldRule::Required
        )]
    );
    assert_eq!(
        (plain.id.as_str(), plain.name.as_str()),
        ("my_relay-2.0", "my_relay-2.0")
    );
    let [endpoint] = plain.endpoints.as_slice() else {
        panic!("one endpoint: {plain:?}");
    };
    assert_eq!(endpoint.id, "my_relay-2.0:openai-chat-completions");
    assert_eq!(endpoint.base_url, "http://localhost:11434");
    assert!(
        endpoint.enabled && endpoint.api_key.is_empty(),
        "a custom endpoint needs no key"
    );
    Ok(())
}

#[tokio::test]
async fn update_validates_the_base_url_and_models() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.create(new_provider("main")).await?;

    let invalid = providers
        .update_endpoint(
            MAIN,
            UpdateEndpointInput {
                base_url: Some("ftp://files.example.com".to_owned()),
                ..Default::default()
            },
        )
        .await;
    let empty = providers
        .update_endpoint(
            MAIN,
            UpdateEndpointInput {
                base_url: Some(" / ".to_owned()),
                ..Default::default()
            },
        )
        .await;
    let blank_model = providers
        .update_endpoint(
            MAIN,
            UpdateEndpointInput {
                models: Some(vec![provider_model("   ")]),
                ..Default::default()
            },
        )
        .await;
    let foreign_param = providers
        .update_endpoint(
            MAIN,
            UpdateEndpointInput {
                models: Some(vec![ProviderModel {
                    params: vec![ParamSpec {
                        key: "thinking_level".to_owned(),
                        domain: ParamDomain::Bool {
                            default_value: Some(true),
                        },
                    }],
                    ..provider_model("m-1")
                }]),
                ..Default::default()
            },
        )
        .await;
    let nan_param = providers
        .update_endpoint(
            MAIN,
            UpdateEndpointInput {
                models: Some(vec![ProviderModel {
                    params: vec![ParamSpec {
                        key: "temperature".to_owned(),
                        domain: ParamDomain::FloatRange {
                            min: f64::NAN,
                            max: 2.0,
                            default_value: None,
                        },
                    }],
                    ..provider_model("m-1")
                }]),
                ..Default::default()
            },
        )
        .await;

    let normalized = providers
        .update_endpoint(
            MAIN,
            UpdateEndpointInput {
                models: Some(vec![ProviderModel {
                    id: "  m-1 ".to_owned(),
                    name: "  ".to_owned(),
                    enabled: true,
                    context_window: Some(128_000),
                    vendor: " openai ".to_owned(),
                    release_date: " 2026-05-01 ".to_owned(),
                    capabilities: vec![CapabilityKey::Tools],
                    params: vec![ParamSpec {
                        key: "stream".to_owned(),
                        domain: ParamDomain::Bool {
                            default_value: Some(true),
                        },
                    }],
                }]),
                ..Default::default()
            },
        )
        .await?
        .endpoints
        .remove(0);

    assert_eq!(
        violations(invalid.err()),
        vec![FieldViolation::new(
            Field::ProviderBaseUrl,
            FieldRule::Malformed
        )]
    );
    assert_eq!(
        violations(empty.err()),
        vec![FieldViolation::new(
            Field::ProviderBaseUrl,
            FieldRule::Required
        )]
    );
    assert_eq!(
        violations(blank_model.err()),
        vec![FieldViolation::new(
            Field::ModelId { model_index: 0 },
            FieldRule::Required
        )]
    );
    assert!(matches!(
        foreign_param,
        Err(ProviderError::ModelParamsInvalid(_))
    ));
    assert_eq!(
        violations(nan_param.err()),
        vec![FieldViolation::new(
            Field::ModelParam {
                model_index: 0,
                param_key: "temperature".to_owned()
            },
            FieldRule::OutOfRange
        )]
    );
    assert_eq!(normalized.models[0].id, "m-1");
    assert_eq!(normalized.models[0].name, "m-1");
    assert_eq!(normalized.models[0].context_window, Some(128_000));
    assert_eq!(normalized.models[0].vendor, "openai");
    assert_eq!(normalized.models[0].release_date, "2026-05-01");
    assert_eq!(normalized.models[0].params.len(), 1);
    assert_eq!(normalized.api_format, ApiFormat::OpenAiChatCompletions);
    Ok(())
}

#[tokio::test]
async fn a_new_data_dir_lists_every_default_without_writing_a_file() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;

    let listed = providers.list().await;
    let web = providers.list_web().await;
    let bound = providers
        .bind(
            "deepseek:anthropic-messages",
            "deepseek-flash",
            WebSearchMode::Off,
            &TurnParams::default(),
        )
        .await?;
    let reset = providers.reset("openai").await?;

    assert_eq!(
        listed.iter().map(|view| &view.id).collect::<Vec<_>>(),
        ["openai", "anthropic", "google", "deepseek", "glm", "kimi"]
    );
    assert!(
        listed.iter().all(|view| view.builtin && !view.resettable),
        "{listed:?}"
    );
    assert!(
        listed
            .iter()
            .flat_map(|view| &view.endpoints)
            .all(|endpoint| !endpoint.enabled
                && endpoint.api_key.is_empty()
                && !endpoint.models.is_empty()),
        "{listed:?}"
    );
    assert_eq!(web.len(), 3);
    assert_eq!(bound.api_format, ApiFormat::AnthropicMessages);
    assert_eq!(reset, listed[0], "nothing to reset");
    assert_eq!(
        fs::read_dir(&dir.0)?.count(),
        0,
        "reading and an empty reset create no file"
    );
    Ok(())
}

#[tokio::test]
async fn the_first_change_stores_a_complete_built_in_provider() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let network = FakeNetwork::offline();
    let providers = service_over(&dir, &network)?;
    providers.create(new_provider("main")).await?;
    let before = providers.list().await;
    let preset = find(&before, "deepseek").ok_or("deepseek missing")?;
    assert_eq!(
        formats(preset),
        [
            ApiFormat::OpenAiChatCompletions,
            ApiFormat::AnthropicMessages
        ]
    );
    let chat = preset.endpoints[0].id.as_str();

    let changed = providers
        .update_endpoint(
            chat,
            UpdateEndpointInput {
                base_url: Some("https://proxy.example.com/v1/".to_owned()),
                api_key: Some("sk-ds".to_owned()),
                enabled: Some(true),
                models: Some(models(&["deepseek-custom"])),
                ..Default::default()
            },
        )
        .await?;

    assert_eq!(
        changed,
        ProviderView {
            resettable: true,
            endpoints: vec![
                ProviderEndpointView {
                    enabled: true,
                    base_url: "https://proxy.example.com/v1".to_owned(),
                    api_key: "sk-ds".to_owned(),
                    models: models(&["deepseek-custom"]),
                    ..preset.endpoints[0].clone()
                },
                preset.endpoints[1].clone(),
            ],
            ..preset.clone()
        },
        "only the addressed endpoint changes, with a key of its own"
    );
    let file: Value = serde_json::from_slice(&fs::read(dir.file())?)?;
    let stored = &file["providers"][1];
    assert_eq!(stored["id"], "deepseek");
    let endpoints = stored["endpoints"].as_object().ok_or("endpoints")?;
    assert_eq!(
        endpoints.keys().collect::<Vec<_>>(),
        ["anthropic-messages", "openai-chat-completions"],
        "the whole preset is copied: {stored}"
    );
    assert_eq!(file["web_providers"], json!([]), "nothing else is copied");

    let listed = providers.list().await;
    let others = |views: &[ProviderView]| -> Vec<ProviderView> {
        let others = views.iter().filter(|view| view.id != "deepseek");
        others.cloned().collect()
    };
    assert_eq!(listed[3], changed, "it stays in catalog order");
    assert_eq!(others(&listed), others(&before));
    assert_eq!(service(&dir)?.list().await, listed, "the files hold it");

    assert_eq!(providers.fetch_models(chat).await?, ["listed"]);
    assert_eq!(
        last_endpoint(&network),
        Some((
            "https://proxy.example.com/v1/models".to_owned(),
            "Bearer sk-ds".to_owned()
        ))
    );
    Ok(())
}

#[tokio::test]
async fn a_blank_name_restores_the_preset_name_or_the_id() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let custom = providers.create(new_provider("main")).await?;

    let built_in = providers.update_provider("glm", "  Proxy  ").await?;
    assert_eq!(
        (built_in.name.as_str(), built_in.resettable),
        ("Proxy", true)
    );
    assert_eq!(
        providers.update_provider("glm", " ").await?.name,
        "Zhipu GLM"
    );

    let renamed = providers.update_provider("main", " Primary ").await?;
    assert_eq!(
        renamed,
        ProviderView {
            name: "Primary".to_owned(),
            ..custom
        }
    );
    assert_eq!(providers.update_provider("main", "").await?.name, "main");
    Ok(())
}

#[tokio::test]
async fn a_built_in_endpoint_is_enabled_only_with_a_key() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let id = "openai:openai-responses";
    let update = |api_key: Option<&str>, enabled| {
        let input = UpdateEndpointInput {
            api_key: api_key.map(str::to_owned),
            enabled,
            ..Default::default()
        };
        providers.update_endpoint(id, input)
    };

    let no_key = update(None, Some(true)).await;
    assert!(
        matches!(no_key, Err(ProviderError::KeyRequired)),
        "{no_key:?}"
    );
    let bad_url = providers
        .update_endpoint(
            id,
            UpdateEndpointInput {
                enabled: Some(true),
                base_url: Some("ftp://files.example.com".to_owned()),
                ..Default::default()
            },
        )
        .await;
    assert_eq!(
        violations(bad_url.err()),
        vec![FieldViolation::new(
            Field::ProviderBaseUrl,
            FieldRule::Malformed
        )],
        "broken fields are reported before the missing key"
    );
    assert!(!dir.file().exists(), "a refused change stores nothing");

    assert!(!update(Some("sk"), None).await?.endpoints[0].enabled);
    let enabled = update(None, Some(true)).await?;
    assert!(enabled.endpoints[0].enabled, "the saved key is enough");
    assert!(
        !enabled.endpoints[1].enabled,
        "each endpoint has its own flag"
    );
    let sibling = providers
        .update_endpoint(
            "openai:openai-chat-completions",
            UpdateEndpointInput {
                enabled: Some(true),
                ..Default::default()
            },
        )
        .await;
    assert!(
        matches!(sibling, Err(ProviderError::KeyRequired)),
        "the key of one endpoint does not serve another: {sibling:?}"
    );

    let refused = update(Some(""), Some(true)).await;
    assert!(
        matches!(refused, Err(ProviderError::KeyRequired)),
        "{refused:?}"
    );
    let cleared = update(Some(""), None).await?;
    assert!(!cleared.endpoints[0].enabled, "clearing the key disables");
    assert_eq!(cleared.endpoints[0].api_key, "");
    Ok(())
}

#[tokio::test]
async fn a_custom_endpoint_stays_enabled_without_a_key() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.create(new_provider("main")).await?;

    let cleared = providers
        .update_endpoint(
            MAIN,
            UpdateEndpointInput {
                api_key: Some(String::new()),
                ..Default::default()
            },
        )
        .await?;

    assert!(cleared.endpoints[0].enabled);
    assert_eq!(cleared.endpoints[0].api_key, "");
    Ok(())
}

#[tokio::test]
async fn endpoints_are_listed_in_canonical_order_whatever_the_order_they_are_added_in()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers
        .create(CreateProviderInput {
            api_format: ApiFormat::GoogleGenerativeAi,
            models: Vec::new(),
            ..new_provider("main")
        })
        .await?;

    let mut added = None;
    for api_format in [
        ApiFormat::AnthropicMessages,
        ApiFormat::OpenAiResponses,
        ApiFormat::OpenAiChatCompletions,
    ] {
        let base_url = " https://relay.example.com/ ";
        added = Some(providers.add_endpoint("main", api_format, base_url).await?);
    }

    let added = added.ok_or("nothing added")?;
    assert_eq!(formats(&added), ApiFormat::ALL);
    assert_eq!(
        find_endpoint(&added, ApiFormat::OpenAiResponses),
        Some(&ProviderEndpointView {
            id: "main:openai-responses".to_owned(),
            api_format: ApiFormat::OpenAiResponses,
            enabled: false,
            base_url: "https://relay.example.com".to_owned(),
            api_path: String::new(),
            api_key: String::new(),
            models: Vec::new(),
        })
    );
    let reopened = service(&dir)?.list().await;
    assert_eq!(find(&reopened, "main"), Some(&added));
    Ok(())
}

#[tokio::test]
async fn endpoints_are_added_once_and_only_to_custom_providers() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.create(new_provider("main")).await?;
    let before = providers.list().await;
    let url = "https://relay.example.com";

    let duplicate = providers
        .add_endpoint("main", ApiFormat::OpenAiChatCompletions, url)
        .await;
    let malformed = providers
        .add_endpoint("main", ApiFormat::OpenAiResponses, "relay.example.com")
        .await;
    assert!(
        matches!(duplicate, Err(ProviderError::EndpointExists)),
        "{duplicate:?}"
    );
    assert_eq!(
        violations(malformed.err()),
        vec![FieldViolation::new(
            Field::ProviderBaseUrl,
            FieldRule::Malformed
        )]
    );
    providers.update_provider("glm", "GLM").await?;
    for id in ["openai", "glm", "missing"] {
        let refused = providers
            .add_endpoint(id, ApiFormat::GoogleGenerativeAi, url)
            .await;
        assert!(
            matches!(refused, Err(ProviderError::NotFound)),
            "{id}: {refused:?}"
        );
    }
    providers.reset("glm").await?;
    assert_eq!(providers.list().await, before);
    Ok(())
}

#[tokio::test]
async fn a_custom_provider_keeps_its_last_endpoint() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let created = providers.create(new_provider("main")).await?;

    let last = providers.remove_endpoint(MAIN).await;
    assert!(matches!(last, Err(ProviderError::LastEndpoint)), "{last:?}");

    providers
        .add_endpoint(
            "main",
            ApiFormat::AnthropicMessages,
            "https://relay.example.com",
        )
        .await?;
    let removed = providers.remove_endpoint("main:anthropic-messages").await?;
    assert_eq!(removed, created);
    providers.update_provider("deepseek", "Proxy").await?;
    for id in ["openai:openai-responses", "deepseek:anthropic-messages"] {
        let refused = providers.remove_endpoint(id).await;
        assert!(
            matches!(refused, Err(ProviderError::NotFound)),
            "{id}: {refused:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn bind_intersects_turn_params_and_handles_all_formats() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let listed = providers.list().await;

    let mut overrides = HashMap::new();
    overrides.insert(
        "reasoning_effort".to_owned(),
        ParamValue::Str("max".to_owned()),
    );
    let bound = providers
        .bind(
            "openai:openai-chat-completions",
            "gpt-5.4",
            WebSearchMode::Off,
            &TurnParams::Explicit(overrides),
        )
        .await?;
    assert_eq!(bound.api_format, ApiFormat::OpenAiChatCompletions);
    assert!(bound.plan.tool_calling);
    assert!(bound.plan.thinking_enabled);
    assert!(!bound.plan.local_web_search);
    assert!(
        bound
            .plan
            .capabilities
            .contains(&CapabilityKey::DeveloperRole)
    );
    assert!(
        bound
            .plan
            .capabilities
            .contains(&CapabilityKey::StreamIncludeUsage)
    );
    assert!(
        bound
            .plan
            .capabilities
            .contains(&CapabilityKey::PromptCacheKey)
    );
    assert_eq!(
        bound.plan.wire.reasoning_effort, None,
        "unsupported max effort stripped for gpt-5.4"
    );

    let resp_default = providers
        .bind(
            "openai:openai-responses",
            "gpt-5.4",
            WebSearchMode::Builtin,
            &TurnParams::default(),
        )
        .await?;
    assert_eq!(resp_default.api_format, ApiFormat::OpenAiResponses);
    assert!(resp_default.plan.tool_calling);
    assert!(resp_default.plan.thinking_enabled);
    assert!(!resp_default.plan.local_web_search);
    assert!(
        !resp_default.plan.local_web_fetch,
        "OpenAI Responses web_search bundles open_page"
    );
    assert!(
        resp_default
            .plan
            .capabilities
            .contains(&CapabilityKey::EncryptedReasoning)
    );
    assert!(
        resp_default
            .plan
            .capabilities
            .contains(&CapabilityKey::PromptCacheKey)
    );
    let resp_wire = resp_default.plan.wire;
    assert_eq!(resp_wire.stream, Some(true));
    assert_eq!(resp_wire.store, Some(false));
    assert!(matches!(
        resp_wire.builtin_web_search,
        Some(BuiltinWebSearchWire::Openai { .. })
    ));

    let anth_provider = find(&listed, "anthropic").ok_or("anthropic preset missing")?;
    assert_eq!(
        anth_provider.endpoints[0]
            .models
            .iter()
            .map(|m| m.id.as_str())
            .collect::<Vec<_>>(),
        [
            "claude-opus-5-5",
            "claude-sonnet-5-5",
            "claude-fable-5-2",
            "claude-haiku-5-5"
        ]
    );
    let anth_default = providers
        .bind(
            &anth_provider.endpoints[0].id,
            "claude-opus-5-5",
            WebSearchMode::Builtin,
            &TurnParams::default(),
        )
        .await?;
    assert_eq!(anth_default.api_format, ApiFormat::AnthropicMessages);
    assert!(anth_default.plan.tool_calling);
    assert!(anth_default.plan.thinking_enabled);
    assert!(!anth_default.plan.local_web_search);
    assert!(
        anth_default.plan.local_web_fetch,
        "Claude web_search_20250305 has no built-in fetch"
    );
    let anth_wire = anth_default.plan.wire;
    assert_eq!(anth_wire.stream, Some(true));
    assert_eq!(anth_wire.max_tokens, Some(128_000));
    assert!(matches!(
        anth_wire.builtin_web_search,
        Some(BuiltinWebSearchWire::Anthropic { .. })
    ));

    let gemini_provider = find(&listed, "google").ok_or("google preset missing")?;
    assert_eq!(
        gemini_provider.endpoints[0]
            .models
            .iter()
            .map(|m| m.id.as_str())
            .collect::<Vec<_>>(),
        [
            "gemini-4-carbon",
            "gemini-4-neon",
            "gemini-4-hydrogen",
            "gemini-3.5-flash-lite"
        ]
    );
    let gem_default = providers
        .bind(
            &gemini_provider.endpoints[0].id,
            "gemini-4-neon",
            WebSearchMode::Builtin,
            &TurnParams::default(),
        )
        .await?;
    assert_eq!(gem_default.api_format, ApiFormat::GoogleGenerativeAi);
    assert!(gem_default.plan.tool_calling);
    assert!(gem_default.plan.thinking_enabled);
    assert!(!gem_default.plan.local_web_search);
    assert!(!gem_default.plan.local_web_fetch);
    let gem_wire = gem_default.plan.wire;
    assert_eq!(gem_wire.stream, Some(true));
    assert_eq!(gem_wire.store, Some(false));
    assert_eq!(
        gem_wire.builtin_web_search,
        Some(BuiltinWebSearchWire::Gemini {
            google_search: true,
            url_context: true,
        })
    );

    for (slug, model_id, expected_fmt) in [
        ("openai", "gpt-5.4", ApiFormat::OpenAiResponses),
        (
            "anthropic",
            "claude-sonnet-5-5",
            ApiFormat::AnthropicMessages,
        ),
        ("google", "gemini-4-carbon", ApiFormat::GoogleGenerativeAi),
    ] {
        let endpoint_id = format_endpoint_id(slug, expected_fmt);
        let b = providers
            .bind(
                &endpoint_id,
                model_id,
                WebSearchMode::Tool,
                &TurnParams::default(),
            )
            .await?;
        assert_eq!(b.api_format, expected_fmt);
        assert!(b.plan.tool_calling);
        assert!(b.plan.local_web_search);
        assert!(b.plan.local_web_fetch);
        let unlisted = providers
            .bind(
                &endpoint_id,
                "unlisted-id",
                WebSearchMode::Tool,
                &TurnParams::default(),
            )
            .await;
        assert!(
            matches!(unlisted, Err(ProviderError::ModelNotFound)),
            "a model {slug} does not list cannot be bound: {unlisted:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn live_models_and_check_errors_are_reported() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.create(new_provider("main")).await?;
    let down = providers
        .create(CreateProviderInput {
            base_url: "https://unreachable.example/".to_owned(),
            ..new_provider("down")
        })
        .await?;

    assert!(
        format!("{providers:?}").starts_with("ProviderService")
            && !format!("{providers:?}").contains("sk-original")
    );
    let fetched = providers.fetch_models(&down.endpoints[0].id).await;
    let Err(ProviderError::Fetch(classified)) = fetched else {
        panic!("an unreachable endpoint fails the model list: {fetched:?}");
    };
    assert_eq!(
        classified,
        Failure::new(
            FailureReason::ProviderUnreachable,
            "connection refused".to_owned()
        ),
        "the model list keeps the adapter's classification"
    );
    assert!(matches!(
        providers.check(MAIN, " model-a ").await,
        Err(ProviderError::Check(_))
    ));
    assert!(matches!(
        providers.check(MAIN, " unlisted ").await,
        Err(ProviderError::ModelNotFound)
    ));
    Ok(())
}

#[tokio::test]
async fn an_api_key_is_stored_as_entered_and_reaches_the_endpoint_after_reopening()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    service(&dir)?.create(new_provider("main")).await?;

    let file: Value = serde_json::from_slice(&fs::read(dir.file())?)?;
    let network = FakeNetwork::offline();
    service_over(&dir, &network)?.fetch_models(MAIN).await?;

    assert!(
        !file.to_string().contains("sk-original"),
        "providers.json holds no key"
    );
    assert!(dir.0.join("auth.db").exists(), "auth.db holds the key");
    let (_, key) = last_endpoint(&network).ok_or("no request")?;
    assert_eq!(key, "Bearer sk-original", "endpoint key");
    Ok(())
}

#[tokio::test]
async fn a_stored_built_in_provider_has_exactly_the_formats_of_its_preset()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let endpoint = |base_url: &str| json!({ "enabled": false, "base_url": base_url, "api_path": "", "models": [] });
    let file = json!({
        "providers": [{
            "id": "deepseek",
            "name": "Proxy",
            "endpoints": {
                "google-generative-ai": endpoint("https://foreign.example.com"),
                "anthropic-messages": endpoint("https://stored.example.com"),
            },
        }],
        "web_providers": [],
    });
    fs::write(dir.file(), file.to_string())?;
    let providers = service(&dir)?;

    let listed = providers.list().await;
    let view = find(&listed, "deepseek").ok_or("deepseek missing")?;
    let urls = |view: &ProviderView| -> Vec<(ApiFormat, String)> {
        let endpoints = view.endpoints.iter();
        endpoints
            .map(|endpoint| (endpoint.api_format, endpoint.base_url.clone()))
            .collect()
    };
    let expected = [
        (
            ApiFormat::OpenAiChatCompletions,
            "https://api.deepseek.com".to_owned(),
        ),
        (
            ApiFormat::AnthropicMessages,
            "https://stored.example.com".to_owned(),
        ),
    ];
    assert_eq!(urls(view), expected);
    assert!(matches!(
        providers
            .fetch_models("deepseek:google-generative-ai")
            .await,
        Err(ProviderError::NotFound)
    ));

    let renamed = providers.update_provider("deepseek", "Renamed").await?;
    assert_eq!(urls(&renamed), expected, "a change keeps them");
    Ok(())
}

#[tokio::test]
async fn a_context_window_may_be_unknown_but_not_zero() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let with_window = |context_window| CreateProviderInput {
        models: vec![
            provider_model("m-1"),
            ProviderModel {
                context_window,
                ..provider_model("m-2")
            },
        ],
        ..new_provider("main")
    };

    let rejected = providers.create(with_window(Some(0))).await;
    assert_eq!(
        violations(rejected.err()),
        vec![FieldViolation::new(
            Field::ModelContextWindow { model_index: 1 },
            FieldRule::OutOfRange
        )]
    );

    let created = providers.create(with_window(None)).await?;
    let windows: Vec<_> = created.endpoints[0]
        .models
        .iter()
        .map(|m| m.context_window)
        .collect();
    assert_eq!(windows, [Some(128_000), None]);
    let stored = fs::read_to_string(dir.file())?;
    assert_eq!(stored.matches("context_window").count(), 1, "{stored}");
    let reopened = service(&dir)?.list().await;
    let reopened = reopened.iter().find(|provider| provider.id == created.id);
    assert_eq!(reopened, Some(&created), "a restart keeps it unknown");
    Ok(())
}

#[tokio::test]
async fn new_models_carry_the_published_window_and_default_the_rest() -> Result<(), Box<dyn Error>>
{
    let dir = TempDir::new()?;
    let network = FakeNetwork::publishing(&deepseek_registry());
    let providers = service_over(&dir, &network)?;

    let built = providers
        .new_models(
            ApiFormat::AnthropicMessages,
            "https://api.deepseek.com/anthropic",
            &["deepseek-chat".to_owned(), "unknown-model".to_owned()],
        )
        .await;

    assert_eq!(
        built.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        ["deepseek-chat", "unknown-model"],
        "one model per requested id, in request order"
    );
    assert_eq!(built[0].context_window, Some(128_000), "models.dev window");
    assert_eq!(built[1].context_window, None, "unknown window");
    assert!(
        built.iter().all(|m| m.enabled
            && m.name == m.id
            && m.vendor.is_empty()
            && m.release_date.is_empty()),
        "enabled models named after their id: {built:?}"
    );
    assert!(
        built[0].capabilities.contains(&CapabilityKey::Tools),
        "the defaults of the API format"
    );
    assert!(
        built[0].params.iter().any(|p| p.key == "max_tokens"),
        "the Anthropic defaults mount max_tokens: {:?}",
        built[0].params
    );
    assert_eq!(network.sent().len(), 1, "one registry fetch");
    Ok(())
}

#[tokio::test]
async fn the_registry_is_fetched_once_per_ttl_and_a_failure_is_retried()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let network = FakeNetwork::publishing(&deepseek_registry());
    let providers = service_over(&dir, &network)?;
    let ids = ["deepseek-chat".to_owned()];

    let first = providers
        .new_models(
            ApiFormat::OpenAiChatCompletions,
            "https://api.deepseek.com",
            &ids,
        )
        .await;
    let cached = providers
        .new_models(
            ApiFormat::OpenAiChatCompletions,
            "https://api.deepseek.com",
            &ids,
        )
        .await;
    assert_eq!(first[0].context_window, Some(128_000), "published window");
    assert_eq!(cached[0].context_window, Some(128_000), "cached window");
    assert_eq!(
        network.sent().len(),
        1,
        "the cached registry serves the second call"
    );

    let offline_network = FakeNetwork::offline();
    let offline = service_over(&dir, &offline_network)?;
    let built = offline
        .new_models(
            ApiFormat::OpenAiChatCompletions,
            "https://api.deepseek.com",
            &ids,
        )
        .await;
    let retried = offline
        .new_models(
            ApiFormat::OpenAiChatCompletions,
            "https://api.deepseek.com",
            &ids,
        )
        .await;

    assert_eq!(built[0].context_window, None, "unknown window");
    assert_eq!(retried[0].context_window, None, "unknown window");
    assert_eq!(
        offline_network.sent().len(),
        2,
        "a failed fetch is not cached"
    );
    Ok(())
}

#[tokio::test]
async fn concurrent_new_models_calls_share_one_registry_fetch() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let network = FakeNetwork::publishing(&deepseek_registry());
    let providers = service_over(&dir, &network)?;
    let ids = ["deepseek-chat".to_owned()];

    let (first, second) = tokio::join!(
        providers.new_models(
            ApiFormat::OpenAiChatCompletions,
            "https://api.deepseek.com",
            &ids
        ),
        providers.new_models(
            ApiFormat::OpenAiChatCompletions,
            "https://api.deepseek.com",
            &ids
        ),
    );

    assert_eq!(
        network.sent().len(),
        1,
        "concurrent callers wait on one fetch"
    );
    assert_eq!(first[0].context_window, Some(128_000), "published window");
    assert_eq!(second[0].context_window, Some(128_000), "published window");
    Ok(())
}

#[tokio::test]
async fn custom_providers_keep_their_creation_order_after_reopening() -> Result<(), Box<dyn Error>>
{
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    for id in ["zeta", "alpha", "mid"] {
        providers.create(new_provider(id)).await?;
    }

    let listed = service(&dir)?.list().await;

    assert_eq!(
        custom_views(&listed)
            .iter()
            .map(|view| view.id.as_str())
            .collect::<Vec<_>>(),
        ["zeta", "alpha", "mid"]
    );
    Ok(())
}

#[tokio::test]
async fn a_failed_write_changes_nothing_and_the_call_succeeds_once_writable()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.create(new_provider("main")).await?;
    let url = "https://relay.example.com";
    let responses = "main:openai-responses";
    providers
        .add_endpoint("main", ApiFormat::OpenAiResponses, url)
        .await?;
    providers.update_provider("deepseek", "Renamed").await?;
    let before = providers.list().await;
    let anthropic = ApiFormat::AnthropicMessages;
    let disabled = || UpdateEndpointInput {
        enabled: Some(false),
        ..Default::default()
    };

    fs::create_dir(dir.staged())?;
    for (call, error) in [
        (
            "create",
            providers.create(new_provider("backup")).await.err(),
        ),
        ("rename", providers.update_provider("glm", "x").await.err()),
        (
            "update",
            providers.update_endpoint(MAIN, disabled()).await.err(),
        ),
        (
            "add",
            providers.add_endpoint("main", anthropic, url).await.err(),
        ),
        ("remove", providers.remove_endpoint(responses).await.err()),
        ("reset", providers.reset("deepseek").await.err()),
        ("delete", providers.delete("main").await.err()),
    ] {
        assert!(
            matches!(error, Some(ProviderError::Store(_))),
            "{call}: {error:?}"
        );
    }
    assert_eq!(providers.list().await, before, "memory unchanged");

    fs::remove_dir(dir.staged())?;
    providers.create(new_provider("backup")).await?;
    providers.update_provider("glm", "x").await?;
    providers.update_endpoint(MAIN, disabled()).await?;
    providers.add_endpoint("main", anthropic, url).await?;
    providers.remove_endpoint(responses).await?;
    providers.reset("deepseek").await?;
    providers.delete("main").await?;
    Ok(())
}

#[tokio::test]
async fn concurrent_creates_and_updates_are_all_kept() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.create(new_provider("main")).await?;

    let ids = ["a", "b", "c", "d"];
    let created = future::join_all(ids.map(|id| providers.create(new_provider(id))));
    let updated = future::join_all(
        [
            UpdateEndpointInput {
                base_url: Some("https://next.example.com".to_owned()),
                ..Default::default()
            },
            UpdateEndpointInput {
                api_key: Some("sk-next".to_owned()),
                ..Default::default()
            },
            UpdateEndpointInput {
                enabled: Some(false),
                ..Default::default()
            },
        ]
        .map(|input| providers.update_endpoint(MAIN, input)),
    );
    let renamed = providers.update_provider("main", "Renamed");
    let (created, updated, renamed) = tokio::join!(created, updated, renamed);
    renamed?;
    for result in created.into_iter().chain(updated) {
        result?;
    }

    let listed = providers.list().await;
    let custom = custom_views(&listed);
    assert_eq!(custom.len(), 5, "every create is kept");
    assert_eq!(custom[0].name, "Renamed");
    let endpoint = &custom[0].endpoints[0];
    assert_eq!(endpoint.base_url, "https://next.example.com");
    assert_eq!(endpoint.api_key, "sk-next");
    assert!(!endpoint.enabled);
    assert_eq!(service(&dir)?.list().await, listed, "the file holds them");
    Ok(())
}

#[tokio::test]
async fn concurrent_creates_of_one_id_store_one_provider() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;

    let results = future::join_all((0..4).map(|_| providers.create(new_provider("main")))).await;

    let taken = results
        .iter()
        .filter(|result| matches!(result, Err(ProviderError::IdentifierTaken)))
        .count();
    assert_eq!(taken, 3, "{results:?}");
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(custom_views(&providers.list().await).len(), 1);
    Ok(())
}

#[tokio::test]
async fn an_unparsable_file_fails_open_and_is_left_untouched() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    fs::write(dir.file(), "{ not json")?;

    let Err(ProviderError::Store(message)) = service(&dir) else {
        return Err("the file was accepted".into());
    };

    assert!(
        message.contains(&dir.file().display().to_string()),
        "{message}"
    );
    assert_eq!(fs::read_to_string(dir.file())?, "{ not json");
    Ok(())
}

#[tokio::test]
async fn capabilities_are_stored_as_keys_in_catalog_order_and_foreign_ones_rejected()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.create(new_provider("main")).await?;
    let with = |capabilities| UpdateEndpointInput {
        models: Some(vec![ProviderModel {
            capabilities,
            ..provider_model("m-1")
        }]),
        ..Default::default()
    };

    let unordered = vec![CapabilityKey::StreamIncludeUsage, CapabilityKey::Tools];
    let updated = providers.update_endpoint(MAIN, with(unordered)).await?;
    let stored = fs::read_to_string(dir.file())?;
    let foreign = providers
        .update_endpoint(MAIN, with(vec![CapabilityKey::GoogleSearch]))
        .await;

    assert_eq!(
        updated.endpoints[0].models[0].capabilities,
        vec![CapabilityKey::Tools, CapabilityKey::StreamIncludeUsage]
    );
    let compact: String = stored.split_whitespace().collect();
    assert!(
        compact.contains(r#""capabilities":["tools","stream_include_usage"]"#),
        "{stored}"
    );
    assert!(matches!(foreign, Err(ProviderError::ModelParamsInvalid(_))));
    assert_eq!(fs::read_to_string(dir.file())?, stored);
    Ok(())
}

/// One model built by `new_models` from `published`, and the number of registry downloads.
async fn new_model(
    api_format: ApiFormat,
    base_url: &str,
    id: &str,
    published: RegistryModel,
) -> Result<(ProviderModel, usize), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let network = FakeNetwork::publishing(&registry(base_url, &[(id, published)]));
    let providers = service_over(&dir, &network)?;
    let built = providers
        .new_models(api_format, base_url, &[id.to_owned()])
        .await;
    let [model] = built.try_into().map_err(|_| "not one model")?;
    assert_eq!(
        validate_and_normalize_params(api_format, model.params.clone()),
        Ok(model.params.clone()),
        "{id}: the parameters can be saved as they are"
    );
    Ok((model, network.sent().len()))
}

fn reasoning(toggle: bool, efforts: &[&str], budget: Option<RegistryBudget>) -> RegistryModel {
    RegistryModel {
        context_window: Some(200_000),
        reasoning: Some(RegistryReasoning {
            toggle,
            efforts: efforts.iter().map(|effort| (*effort).to_owned()).collect(),
            budget,
        }),
        ..RegistryModel::default()
    }
}

/// The domains of the parameters named in `keys`, as JSON by parameter name.
fn domains(model: &ProviderModel, keys: &[&str]) -> Result<Value, serde_json::Error> {
    model
        .params
        .iter()
        .filter(|spec| keys.contains(&spec.key.as_str()))
        .map(|spec| Ok((spec.key.clone(), serde_json::to_value(&spec.domain)?)))
        .collect()
}

#[tokio::test]
async fn a_model_a_vendor_preset_lists_is_copied_without_a_registry_download()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let presets = service(&dir)?;
    let listed = presets.list().await;
    let messages = find(&listed, "deepseek")
        .and_then(|view| find_endpoint(view, ApiFormat::AnthropicMessages))
        .ok_or("deepseek messages endpoint missing")?;

    let (copied, fetches) = new_model(
        ApiFormat::AnthropicMessages,
        "https://API.deepseek.com/other",
        "deepseek-flash",
        RegistryModel::default(),
    )
    .await?;
    let (other_host, _) = new_model(
        ApiFormat::AnthropicMessages,
        "https://proxy.example.com",
        "deepseek-flash",
        RegistryModel::default(),
    )
    .await?;

    assert_eq!(copied, messages.models[0]);
    assert_eq!(copied.name, "DeepSeek Flash");
    assert_eq!(fetches, 0);
    assert_eq!(
        other_host.name, "deepseek-flash",
        "a proxy is not the vendor"
    );
    Ok(())
}

#[tokio::test]
async fn published_metadata_fills_a_model_of_an_unknown_endpoint() -> Result<(), Box<dyn Error>> {
    let published = RegistryModel {
        max_output_tokens: Some(64_000),
        tool_call: Some(false),
        image_input: true,
        audio_input: true,
        release_date: Some("2026-10-15".to_owned()),
        reasoning_field: Some("reasoning_content".to_owned()),
        ..reasoning(true, &["none", "low", "max", "ultra"], None)
    };
    let url = "https://models.example.com/v1";

    let (chat, _) = new_model(
        ApiFormat::OpenAiChatCompletions,
        url,
        "m",
        published.clone(),
    )
    .await?;
    let (messages, _) =
        new_model(ApiFormat::AnthropicMessages, url, "m", published.clone()).await?;
    let (responses, _) = new_model(ApiFormat::OpenAiResponses, url, "m", published).await?;

    assert_eq!(chat.context_window, Some(200_000));
    assert_eq!(chat.release_date, "2026-10-15");
    assert_eq!(
        chat.capabilities,
        vec![
            CapabilityKey::StreamIncludeUsage,
            CapabilityKey::AlwaysReplayReasoning,
            CapabilityKey::ImageInput,
            CapabilityKey::AudioInput
        ]
    );
    assert_eq!(
        messages.capabilities,
        vec![
            CapabilityKey::AlwaysReplayReasoning,
            CapabilityKey::ImageInput
        ],
        "the Messages API takes no audio"
    );
    assert_eq!(
        responses.capabilities,
        vec![CapabilityKey::InlineInstructions, CapabilityKey::ImageInput],
        "vendor-specific features stay off on an unknown endpoint"
    );
    let toggle = json!({ "kind": "enum", "values": ["enabled", "disabled"] });
    let keys = ["reasoning_effort", "effort", "thinking", "max_tokens"];
    assert_eq!(
        domains(&chat, &keys)?,
        json!({
            "reasoning_effort": { "kind": "enum", "values": ["none", "low", "max"] },
            "thinking": toggle,
        })
    );
    assert_eq!(
        domains(&messages, &keys)?,
        json!({
            "effort": { "kind": "enum", "values": ["low", "max"] },
            "thinking": { "kind": "enum", "values": ["adaptive", "disabled"] },
            "max_tokens": {
                "kind": "int_range", "min": 1, "max": 64_000, "default_value": 64_000
            },
        })
    );
    Ok(())
}

#[tokio::test]
async fn a_published_output_limit_that_fills_the_window_leaves_room_for_the_prompt()
-> Result<(), Box<dyn Error>> {
    for (context_window, max_output_tokens, default_value) in [
        (Some(200_000), 199_999, 199_999),
        (Some(200_000), 200_000, 32_768),
        (Some(128_000), 200_000, 32_768),
        (Some(8_192), 8_192, 8_192),
        (None, 1_000_000, 32_768),
        (None, 64_000, 32_768),
        (None, 8_192, 8_192),
    ] {
        let published = RegistryModel {
            context_window,
            max_output_tokens: Some(max_output_tokens),
            ..RegistryModel::default()
        };
        let url = "https://models.example.com/v1";
        let (model, _) = new_model(ApiFormat::AnthropicMessages, url, "m", published).await?;

        assert_eq!(
            domains(&model, &["max_tokens"])?,
            json!({ "max_tokens": {
                "kind": "int_range",
                "min": 1,
                "max": max_output_tokens,
                "default_value": default_value
            } }),
            "{context_window:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn published_reasoning_budgets_and_levels_follow_the_format() -> Result<(), Box<dyn Error>> {
    let keys = [
        "thinking",
        "thinking_budget_tokens",
        "thinking_level",
        "thinking_budget",
        "include_thoughts",
        "max_tokens",
        "max_output_tokens",
    ];
    let budget = |min, max| Some(RegistryBudget { min, max });

    let (claude, _) = new_model(
        ApiFormat::AnthropicMessages,
        "https://claude.example.com",
        "claude",
        reasoning(true, &[], budget(Some(1), Some(32_000))),
    )
    .await?;
    let (levels, _) = new_model(
        ApiFormat::GoogleGenerativeAi,
        "https://gemini.example.com",
        "gemini-4",
        reasoning(false, &["low", "high"], None),
    )
    .await?;
    let (budgeted, _) = new_model(
        ApiFormat::GoogleGenerativeAi,
        "https://gemini.example.com",
        "gemini-2.5",
        reasoning(false, &[], budget(Some(128), Some(32_768))),
    )
    .await?;
    let (plain, _) = new_model(
        ApiFormat::GoogleGenerativeAi,
        "https://gemini.example.com",
        "gemma",
        RegistryModel::default(),
    )
    .await?;

    assert_eq!(
        domains(&claude, &keys)?,
        json!({
            "thinking": { "kind": "enum", "values": ["enabled", "disabled"] },
            "thinking_budget_tokens": {
                "kind": "int_range", "min": 1, "max": 32_000, "default_value": 1
            },
            "max_tokens": {
                "kind": "int_range", "min": 1, "default_value": 32_768
            },
        }),
        "an unknown output limit keeps the default of the format"
    );
    let thoughts = json!({ "kind": "bool", "default_value": true });
    assert_eq!(
        domains(&levels, &keys)?,
        json!({
            "thinking_level": { "kind": "enum", "values": ["LOW", "HIGH"] },
            "include_thoughts": thoughts,
        })
    );
    assert_eq!(
        domains(&budgeted, &keys)?,
        json!({
            "thinking_budget": { "kind": "int_range", "min": 128, "max": 32_768 },
            "include_thoughts": thoughts,
        })
    );
    assert_eq!(domains(&plain, &keys)?, json!({}));
    assert_eq!(plain.context_window, None, "unknown window");
    Ok(())
}

#[tokio::test]
async fn published_limits_no_request_can_satisfy_are_left_out() -> Result<(), Box<dyn Error>> {
    let inverted = RegistryBudget {
        min: Some(4096),
        max: Some(1024),
    };
    let published = RegistryModel {
        max_output_tokens: Some(0),
        ..reasoning(false, &[], Some(inverted))
    };
    let url = "https://models.example.com";
    let keys = ["thinking_budget_tokens", "thinking_budget", "max_tokens"];

    let (messages, _) =
        new_model(ApiFormat::AnthropicMessages, url, "m", published.clone()).await?;
    let (gemini, _) = new_model(ApiFormat::GoogleGenerativeAi, url, "m", published).await?;

    assert_eq!(
        domains(&messages, &keys)?,
        json!({ "max_tokens": { "kind": "int_range", "min": 1, "default_value": 32_768 } })
    );
    assert_eq!(domains(&gemini, &keys)?, json!({}));
    Ok(())
}

#[tokio::test]
async fn a_newer_model_on_a_vendor_endpoint_gets_the_features_of_its_api()
-> Result<(), Box<dyn Error>> {
    let web_params = ["web_search_context_size", "web_search_max_uses"];
    let reasons = reasoning(false, &["low"], None);

    let (responses, _) = new_model(
        ApiFormat::OpenAiResponses,
        "https://api.openai.com/v1",
        "gpt-next",
        reasons.clone(),
    )
    .await?;
    let (instant, _) = new_model(
        ApiFormat::OpenAiResponses,
        "https://api.openai.com/v1",
        "gpt-instant",
        RegistryModel::default(),
    )
    .await?;
    let (chat, _) = new_model(
        ApiFormat::OpenAiChatCompletions,
        "https://api.openai.com/v1",
        "gpt-next",
        reasons.clone(),
    )
    .await?;
    let (glm, _) = new_model(
        ApiFormat::OpenAiChatCompletions,
        "https://open.bigmodel.cn/api/paas/v4",
        "glm-next",
        reasons,
    )
    .await?;

    assert!(
        responses
            .capabilities
            .contains(&CapabilityKey::EncryptedReasoning)
    );
    assert!(
        !instant
            .capabilities
            .contains(&CapabilityKey::EncryptedReasoning),
        "a model that does not reason has nothing to encrypt"
    );
    assert_eq!(
        domains(&responses, &web_params)?,
        json!({ "web_search_context_size": {
            "kind": "enum", "values": ["low", "medium", "high"], "default_value": "medium"
        } })
    );
    assert!(chat.capabilities.contains(&CapabilityKey::DeveloperRole));
    assert_eq!(
        domains(&chat, &web_params)?,
        json!({}),
        "only search models take web search options on Chat Completions"
    );
    assert!(
        glm.capabilities.contains(&CapabilityKey::GlmWebSearch)
            && !glm.capabilities.contains(&CapabilityKey::DeveloperRole)
    );
    Ok(())
}

#[tokio::test]
async fn presets_mount_the_protocol_behavior_each_vendor_requires() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;

    let mut seen = Vec::new();
    for preset in providers.list().await {
        for endpoint in preset.endpoints {
            let api_format = endpoint.api_format;
            for model in &endpoint.models {
                let plan = providers
                    .bind(
                        &endpoint.id,
                        &model.id,
                        WebSearchMode::Off,
                        &TurnParams::default(),
                    )
                    .await?
                    .plan;
                let limits = [
                    plan.wire.max_tokens,
                    plan.wire.max_completion_tokens,
                    plan.wire.max_output_tokens,
                ];
                assert_eq!(
                    limits.iter().any(Option::is_some),
                    api_format == ApiFormat::AnthropicMessages,
                    "only the Messages API gets a default output limit: {}",
                    model.id
                );
                let caps = &model.capabilities;
                if caps.contains(&CapabilityKey::AlwaysReplayReasoning)
                    || caps.contains(&CapabilityKey::ThinkingBlockBinding)
                {
                    seen.push((
                        api_format,
                        model.id.clone(),
                        caps.contains(&CapabilityKey::InlineInstructions),
                    ));
                }
            }
        }
    }
    let expected = [
        (ApiFormat::AnthropicMessages, "claude-opus-5-5", true),
        (ApiFormat::AnthropicMessages, "claude-sonnet-5-5", true),
        (ApiFormat::AnthropicMessages, "claude-fable-5-2", true),
        (ApiFormat::AnthropicMessages, "claude-haiku-5-5", true),
        (ApiFormat::OpenAiChatCompletions, "deepseek-flash", true),
        (ApiFormat::OpenAiChatCompletions, "deepseek-v4-pro", false),
        (ApiFormat::AnthropicMessages, "deepseek-flash", true),
        (ApiFormat::AnthropicMessages, "deepseek-v4-pro", false),
        (ApiFormat::OpenAiChatCompletions, "kimi-k2.5", false),
    ];
    assert_eq!(
        seen,
        expected.map(|(format, id, inline)| (format, id.to_owned(), inline))
    );
    Ok(())
}

#[tokio::test]
async fn default_model_persists_validates_skips_unchanged_writes_and_survives_disabling()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let (_, initial) = providers.list_with_default().await;
    assert_eq!(initial, None);

    providers.set_default_model(None).await?;
    assert!(
        !dir.file().exists(),
        "clearing an unset default writes nothing"
    );

    providers.create(new_provider("main")).await?;
    let choice = ModelChoice {
        endpoint_id: MAIN.to_owned(),
        model: "model-a".to_owned(),
    };
    providers.set_default_model(Some(choice.clone())).await?;
    assert_eq!(providers.list_with_default().await.1, Some(choice.clone()));
    assert_eq!(
        service(&dir)?.list_with_default().await.1,
        Some(choice.clone()),
        "persists across reopen"
    );

    fs::create_dir(dir.staged())?;
    providers.set_default_model(Some(choice.clone())).await?;
    fs::remove_dir(dir.staged())?;

    providers
        .update_endpoint(
            MAIN,
            UpdateEndpointInput {
                models: Some(vec![ProviderModel {
                    enabled: false,
                    ..provider_model("model-a")
                }]),
                ..UpdateEndpointInput::default()
            },
        )
        .await?;
    assert_eq!(
        providers.list_with_default().await.1,
        Some(choice.clone()),
        "disabling the model keeps the stored default"
    );

    providers.delete("main").await?;
    assert_eq!(
        providers.list_with_default().await.1,
        Some(choice),
        "deleting the provider keeps the stored default"
    );

    providers.set_default_model(None).await?;
    assert_eq!(service(&dir)?.list_with_default().await.1, None);
    fs::create_dir(dir.staged())?;
    providers.set_default_model(None).await?;
    fs::remove_dir(dir.staged())?;
    Ok(())
}

#[tokio::test]
async fn default_model_rejects_invalid_and_unavailable_targets_and_reads_legacy_files()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    fs::write(dir.file(), r#"{"providers":[]}"#)?;
    let providers = service(&dir)?;
    assert_eq!(providers.list_with_default().await.1, None);

    providers
        .create(CreateProviderInput {
            models: vec![
                provider_model("enabled-m"),
                ProviderModel {
                    enabled: false,
                    ..provider_model("disabled-m")
                },
            ],
            ..new_provider("main")
        })
        .await?;

    let choice = |endpoint_id: &str, model: &str| {
        Some(ModelChoice {
            endpoint_id: endpoint_id.to_owned(),
            model: model.to_owned(),
        })
    };
    assert!(matches!(
        providers.set_default_model(choice(" ", "enabled-m")).await,
        Err(ProviderError::ModelRequired)
    ));
    assert!(matches!(
        providers.set_default_model(choice(MAIN, " ")).await,
        Err(ProviderError::ModelRequired)
    ));
    assert!(matches!(
        providers
            .set_default_model(choice("malformed", "enabled-m"))
            .await,
        Err(ProviderError::NotFound)
    ));
    assert!(matches!(
        providers
            .set_default_model(choice("missing:openai-chat-completions", "enabled-m"))
            .await,
        Err(ProviderError::NotFound)
    ));
    assert!(matches!(
        providers
            .set_default_model(choice(MAIN, "disabled-m"))
            .await,
        Err(ProviderError::ModelNotFound)
    ));
    assert!(matches!(
        providers.set_default_model(choice(MAIN, "unknown")).await,
        Err(ProviderError::ModelNotFound)
    ));
    assert!(matches!(
        providers
            .set_default_model(choice("deepseek:openai-chat-completions", "deepseek-flash"))
            .await,
        Err(ProviderError::ModelNotFound)
    ));
    Ok(())
}
