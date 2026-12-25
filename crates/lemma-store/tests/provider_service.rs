//! Provider flows against `providers.json` in a temporary data directory.

use std::collections::{BTreeMap, HashMap};
use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use futures::future;

use lemma_core::{
    Adapter, ApiFormat, BoxEventStream, BuiltinWebSearchWire, Connector, Endpoint, Failure,
    FailureReason, Field, FieldRule, FieldViolation, ModelCapabilities, ModelError, ModelRegistry,
    ModelRequest, ParamDomain, ParamSpec, ParamValue, RegistryBudget, RegistryModel,
    RegistryProvider, RegistryReasoning, TurnParams, WebSearchMode, new_model_defaults,
    validate_and_normalize_params,
};
use lemma_store::provider::{
    CreateProviderInput, ProviderError, ProviderModel, ProviderService, ProviderSource,
    ProviderView, UpdateProviderInput,
};
use serde_json::{Value, json};
use tokio::task;
use uuid::Uuid;

#[derive(Debug)]
struct BoundEndpoint(Endpoint);

impl Adapter for BoundEndpoint {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Err(ModelError::new(Failure::new(
            FailureReason::ProviderUnreachable,
            format!("refused at {} with {}", self.0.base_url, self.0.api_key),
        )))
    }
}

#[derive(Debug)]
struct EndpointConnector;

impl Connector for EndpointConnector {
    type Adapter = BoundEndpoint;

    fn connect(&self, endpoint: Endpoint) -> BoundEndpoint {
        BoundEndpoint(endpoint)
    }

    async fn list_models(&self, endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        if endpoint.base_url.contains("unreachable") {
            return Err(ModelError::new(Failure::new(
                FailureReason::ProviderUnreachable,
                "connection refused".to_owned(),
            )));
        }
        Ok(vec![
            endpoint.api_format.as_str().to_owned(),
            endpoint.base_url,
            endpoint.models_path,
            endpoint.api_key,
        ])
    }

    async fn fetch_model_registry(&self) -> Result<ModelRegistry, ModelError> {
        Err(ModelError::new(Failure::new(
            FailureReason::ProviderUnreachable,
            "models.dev unreachable".to_owned(),
        )))
    }
}

#[derive(Debug)]
struct RegistryConnector {
    fetches: Arc<AtomicUsize>,
    registry: Option<ModelRegistry>,
}

impl Connector for RegistryConnector {
    type Adapter = BoundEndpoint;

    fn connect(&self, endpoint: Endpoint) -> BoundEndpoint {
        BoundEndpoint(endpoint)
    }

    async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        Ok(Vec::new())
    }

    async fn fetch_model_registry(&self) -> Result<ModelRegistry, ModelError> {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        task::yield_now().await;
        self.registry.clone().ok_or_else(|| {
            ModelError::new(Failure::new(
                FailureReason::ProviderUnreachable,
                "models.dev unreachable".to_owned(),
            ))
        })
    }
}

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

fn service(dir: &TempDir) -> Result<ProviderService<EndpointConnector>, ProviderError> {
    ProviderService::open(&dir.0, EndpointConnector)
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
    views
        .iter()
        .filter(|view| view.source == ProviderSource::Custom)
        .collect()
}

fn find_predefined<'views>(
    views: &'views [ProviderView],
    identifier: &str,
) -> Option<&'views ProviderView> {
    views
        .iter()
        .find(|v| v.source == ProviderSource::Predefined && v.identifier == identifier)
}

fn new_provider(identifier: &str) -> CreateProviderInput {
    CreateProviderInput {
        api_format: ApiFormat::OpenAiChatCompletions,
        identifier: identifier.to_owned(),
        name: "Main".to_owned(),
        base_url: "https://api.example.com/v1/".to_owned(),
        api_key: "sk-original".to_owned(),
        api_path: "/chat".to_owned(),
        models_path: "/models".to_owned(),
        models: models(&["model-a"]),
    }
}

#[tokio::test]
async fn an_identifier_is_unique_among_custom_providers() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.create(new_provider("main")).await?;

    let duplicate = providers.create(new_provider("main")).await;
    let other_identifier = providers.create(new_provider("backup")).await;
    providers.seed_defaults().await?;
    let preset_identifier = providers.create(new_provider("google")).await;

    assert!(
        matches!(duplicate, Err(ProviderError::IdentifierTaken)),
        "duplicate custom identifier: {duplicate:?}"
    );
    assert!(
        other_identifier.is_ok(),
        "other identifier: {other_identifier:?}"
    );
    assert!(
        preset_identifier.is_ok(),
        "a predefined identifier is free: {preset_identifier:?}"
    );
    Ok(())
}

#[tokio::test]
async fn update_changes_only_the_given_fields() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let before = providers.create(new_provider("main")).await?;

    let toggled = providers
        .update(
            before.id,
            UpdateProviderInput {
                enabled: Some(false),
                models: Some(models(&["model-b"])),
                ..Default::default()
            },
        )
        .await?;
    let rekeyed = providers
        .update(
            before.id,
            UpdateProviderInput {
                api_key: Some("sk-replaced".to_owned()),
                ..Default::default()
            },
        )
        .await?;
    let renamed = providers
        .update(
            before.id,
            UpdateProviderInput {
                name: Some("  Primary  ".to_owned()),
                base_url: Some(" https://next.example.com/v2/ ".to_owned()),
                api_path: Some(" /v2/chat ".to_owned()),
                models_path: Some(" /v2/models ".to_owned()),
                ..Default::default()
            },
        )
        .await?;
    let untouched = providers
        .update(before.id, UpdateProviderInput::default())
        .await?;
    let missing = providers
        .update(Uuid::new_v4(), UpdateProviderInput::default())
        .await;
    let bound = providers
        .bind(
            before.id,
            "model-b",
            WebSearchMode::Tool,
            &TurnParams::default(),
        )
        .await?
        .adapter;

    assert!(!toggled.enabled, "enabled flag");
    assert_eq!(toggled.models, models(&["model-b"]), "model list");
    assert_eq!(toggled.name, before.name, "name");
    assert_eq!(toggled.base_url, before.base_url, "base URL");
    assert_eq!(toggled.api_key, "sk-original", "api key preserved");
    assert_eq!(toggled.api_path, before.api_path, "generation path");
    assert_eq!(toggled.models_path, before.models_path, "model-list path");
    assert_eq!(rekeyed.api_key, "sk-replaced", "replaced api key");
    assert!(!rekeyed.enabled, "enabled flag after the key change");
    assert_eq!(bound.0.api_key, "sk-replaced", "key the adapter opens");
    assert_eq!(renamed.name, "Primary", "trimmed updated name");
    assert_eq!(
        renamed.base_url, "https://next.example.com/v2",
        "trimmed updated base URL"
    );
    assert_eq!(renamed.api_path, "/v2/chat", "trimmed updated api path");
    assert_eq!(
        renamed.models_path, "/v2/models",
        "trimmed updated models path"
    );
    assert_eq!(
        untouched.api_key, "sk-replaced",
        "an empty update returns the stored provider"
    );
    assert!(
        matches!(missing, Err(ProviderError::NotFound)),
        "updating a missing provider: {missing:?}"
    );
    Ok(())
}

#[tokio::test]
async fn delete_removes_only_the_target_custom_provider() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let doomed = providers.create(new_provider("main")).await?;
    let kept = providers.create(new_provider("backup")).await?;

    providers.delete(doomed.id).await?;
    let again = providers.delete(doomed.id).await;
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
async fn create_validates_identifiers_and_http_base_urls() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;

    let blank = providers.create(new_provider("  ")).await;
    let non_ascii = providers.create(new_provider("主要")).await;
    let control = providers.create(new_provider("main\u{7}")).await;
    let delete = providers.create(new_provider("main\u{7f}")).await;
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
            ..new_provider(" my provider~ ")
        })
        .await?;

    assert_eq!(
        violations(blank.err()),
        vec![FieldViolation::new(
            Field::ProviderIdentifier,
            FieldRule::Required
        )]
    );
    for malformed in [non_ascii, control, delete] {
        assert_eq!(
            violations(malformed.err()),
            vec![FieldViolation::new(
                Field::ProviderIdentifier,
                FieldRule::Malformed
            )]
        );
    }
    assert_eq!(
        violations(no_base_url.err()),
        vec![FieldViolation::new(
            Field::ProviderBaseUrl,
            FieldRule::Required
        )]
    );
    assert_eq!(
        (plain.identifier.as_str(), plain.name.as_str()),
        ("my provider~", "my provider~")
    );
    assert_eq!(plain.base_url, "http://localhost:11434");
    assert_eq!(plain.api_key, "");
    Ok(())
}

#[tokio::test]
async fn update_validates_base_url_normalizes_blank_names_and_validates_model_params()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let before = providers.create(new_provider("main")).await?;

    let invalid = providers
        .update(
            before.id,
            UpdateProviderInput {
                base_url: Some("ftp://files.example.com".to_owned()),
                ..Default::default()
            },
        )
        .await;
    let empty = providers
        .update(
            before.id,
            UpdateProviderInput {
                base_url: Some(" / ".to_owned()),
                ..Default::default()
            },
        )
        .await;
    let blank_model = providers
        .update(
            before.id,
            UpdateProviderInput {
                models: Some(vec![provider_model("   ")]),
                ..Default::default()
            },
        )
        .await;
    let foreign_param = providers
        .update(
            before.id,
            UpdateProviderInput {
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
        .update(
            before.id,
            UpdateProviderInput {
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
        .update(
            before.id,
            UpdateProviderInput {
                name: Some("   ".to_owned()),
                models: Some(vec![ProviderModel {
                    id: "  m-1 ".to_owned(),
                    name: "  ".to_owned(),
                    enabled: true,
                    context_window: Some(128_000),
                    vendor: " openai ".to_owned(),
                    release_date: " 2026-05-01 ".to_owned(),
                    capabilities: ModelCapabilities {
                        tools: true,
                        ..Default::default()
                    },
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
        .await?;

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
    assert_eq!(normalized.name, "main");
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
async fn predefined_providers_seed_explicitly_edit_track_dirty_state_and_reset()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let custom = providers.create(new_provider("deepseek")).await?;

    let unseeded = providers.list().await;
    assert_eq!(
        unseeded.len(),
        1,
        "list() does not seed predefined providers on read path"
    );

    providers.seed_defaults().await?;
    let first = providers.list().await;
    providers.seed_defaults().await?;
    let second = providers.list().await;
    assert_eq!(second, first, "idempotent seeding");

    let ds = find_predefined(&first, "deepseek").ok_or("deepseek missing")?;
    assert_eq!(
        ds.formats,
        [
            ApiFormat::OpenAiChatCompletions,
            ApiFormat::AnthropicMessages
        ],
        "formats in preset order"
    );
    assert_eq!(ds.name, "DeepSeek");
    assert_eq!(ds.api_format, ApiFormat::OpenAiChatCompletions);
    assert_eq!(ds.base_url, "https://api.deepseek.com");
    assert!(!ds.enabled);
    assert!(!ds.preset_modified);
    let custom_view = custom_views(&first)[0];
    assert_eq!(custom_view.id, custom.id);
    assert_eq!(custom_view.formats, [ApiFormat::OpenAiChatCompletions]);

    let no_key = providers
        .update(
            ds.id,
            UpdateProviderInput {
                enabled: Some(true),
                ..Default::default()
            },
        )
        .await;
    assert!(matches!(no_key, Err(ProviderError::KeyRequired)));

    let no_key_bad_url = providers
        .update(
            ds.id,
            UpdateProviderInput {
                enabled: Some(true),
                base_url: Some("ftp://files.example.com".to_owned()),
                ..Default::default()
            },
        )
        .await;
    assert_eq!(
        violations(no_key_bad_url.err()),
        vec![FieldViolation::new(
            Field::ProviderBaseUrl,
            FieldRule::Malformed
        )]
    );

    let customized = providers
        .update(
            ds.id,
            UpdateProviderInput {
                name: Some("DeepSeek Proxy".to_owned()),
                base_url: Some("https://proxy.example.com/v1/".to_owned()),
                api_key: Some("sk-ds".to_owned()),
                enabled: Some(true),
                models: Some(models(&["deepseek-custom"])),
                ..Default::default()
            },
        )
        .await?;
    assert!(customized.enabled);
    assert!(customized.preset_modified, "dirty after customization");
    assert_eq!(customized.base_url, "https://proxy.example.com/v1");

    let fetched = providers.fetch_models(ds.id).await?;
    assert_eq!(
        fetched,
        [
            "openai-chat-completions",
            "https://proxy.example.com/v1",
            "",
            "sk-ds"
        ]
    );
    assert!(matches!(
        providers.delete(ds.id).await,
        Err(ProviderError::NotFound)
    ));
    assert!(matches!(
        providers.reset(custom.id).await,
        Err(ProviderError::NotFound)
    ));

    let reset = providers.reset(ds.id).await?;
    assert!(!reset.preset_modified, "clean after reset");
    assert_eq!(reset.name, "DeepSeek");
    assert_eq!(reset.base_url, "https://api.deepseek.com");
    assert_eq!(reset.api_key, "sk-ds", "api key preserved across reset");
    assert!(reset.enabled, "enabled preserved across reset");
    assert_eq!(reset.models.len(), 2);

    let disabled = providers
        .update(
            ds.id,
            UpdateProviderInput {
                enabled: Some(false),
                ..Default::default()
            },
        )
        .await?;
    let reenabled = providers
        .update(
            ds.id,
            UpdateProviderInput {
                enabled: Some(true),
                ..Default::default()
            },
        )
        .await?;
    assert!(!disabled.enabled);
    assert!(reenabled.enabled, "re-enabling reuses the saved key");
    assert_eq!(reenabled.api_key, "sk-ds");

    let blank_name = providers
        .update(
            ds.id,
            UpdateProviderInput {
                name: Some("   ".to_owned()),
                ..Default::default()
            },
        )
        .await?;
    assert_eq!(blank_name.name, "DeepSeek");
    assert!(!blank_name.preset_modified);

    let cleared = providers
        .update(
            ds.id,
            UpdateProviderInput {
                api_key: Some(String::new()),
                ..Default::default()
            },
        )
        .await?;
    assert!(
        !cleared.enabled,
        "clearing key disables predefined provider"
    );
    assert_eq!(cleared.api_key, "");
    Ok(())
}

fn switch_to(api_format: ApiFormat) -> UpdateProviderInput {
    UpdateProviderInput {
        api_format: Some(api_format),
        ..Default::default()
    }
}

#[tokio::test]
async fn switching_the_format_keeps_the_settings_of_each_format_and_shares_the_key()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.seed_defaults().await?;
    let preset = find_predefined(&providers.list().await, "deepseek")
        .ok_or("deepseek missing")?
        .clone();

    let chat = providers
        .update(
            preset.id,
            UpdateProviderInput {
                api_key: Some("sk-ds".to_owned()),
                enabled: Some(true),
                base_url: Some("https://chat.example.com".to_owned()),
                api_path: Some("/chat".to_owned()),
                models_path: Some("/list".to_owned()),
                models: Some(models(&["custom-chat"])),
                ..Default::default()
            },
        )
        .await?;
    let messages = providers
        .update(preset.id, switch_to(ApiFormat::AnthropicMessages))
        .await?;
    assert_eq!(messages.api_format, ApiFormat::AnthropicMessages);
    assert_eq!(messages.base_url, "https://api.deepseek.com/anthropic");
    assert_eq!(
        (messages.api_path.as_str(), messages.models_path.as_str()),
        ("", "")
    );
    assert_eq!(messages.models.len(), 2, "preset models of the format");
    assert_eq!(messages.api_key, "sk-ds", "one key for every format");
    assert!(messages.enabled);
    assert_eq!(messages.formats, preset.formats);

    let edited = providers
        .update(
            preset.id,
            UpdateProviderInput {
                base_url: Some("https://messages.example.com".to_owned()),
                api_key: Some("sk-next".to_owned()),
                ..Default::default()
            },
        )
        .await?;
    let reopened = service(&dir)?;
    let bound = reopened
        .bind(
            preset.id,
            "deepseek-flash",
            WebSearchMode::Off,
            &TurnParams::default(),
        )
        .await?;
    assert_eq!(bound.api_format, ApiFormat::AnthropicMessages);
    assert_eq!(bound.adapter.0.base_url, "https://messages.example.com");
    assert_eq!(bound.adapter.0.api_key, "sk-next");

    let chat_again = reopened
        .update(preset.id, switch_to(ApiFormat::OpenAiChatCompletions))
        .await?;
    assert_eq!(
        chat_again,
        ProviderView {
            api_key: "sk-next".to_owned(),
            ..chat
        },
        "the format returns with the endpoint and models it was left with"
    );
    let messages_again = reopened
        .update(preset.id, switch_to(ApiFormat::AnthropicMessages))
        .await?;
    assert_eq!(messages_again, edited);

    let reset = reopened.reset(preset.id).await?;
    assert_eq!(
        reset,
        ProviderView {
            api_key: "sk-next".to_owned(),
            enabled: true,
            ..preset.clone()
        },
        "a reset returns to the default format of the preset"
    );
    let messages_after_reset = reopened
        .update(preset.id, switch_to(ApiFormat::AnthropicMessages))
        .await?;
    assert_eq!(
        messages_after_reset.base_url, "https://api.deepseek.com/anthropic",
        "a reset restores the formats that were not active too"
    );
    assert!(
        messages_after_reset.preset_modified,
        "a format other than the default is a change a reset undoes"
    );
    let default_again = reopened
        .update(preset.id, switch_to(ApiFormat::OpenAiChatCompletions))
        .await?;
    assert!(!default_again.preset_modified, "nothing left to reset");
    Ok(())
}

#[tokio::test]
async fn a_switch_applies_the_other_fields_to_the_new_format() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.seed_defaults().await?;
    let id = find_predefined(&providers.list().await, "deepseek")
        .ok_or("deepseek missing")?
        .id;
    let max_tokens = ProviderModel {
        params: new_model_defaults(ApiFormat::AnthropicMessages).1,
        ..provider_model("m")
    };

    let switched = providers
        .update(
            id,
            UpdateProviderInput {
                base_url: Some("https://messages.example.com".to_owned()),
                models: Some(vec![max_tokens.clone()]),
                ..switch_to(ApiFormat::AnthropicMessages)
            },
        )
        .await?;
    let chat = providers
        .update(id, switch_to(ApiFormat::OpenAiChatCompletions))
        .await?;

    assert_eq!(switched.base_url, "https://messages.example.com");
    assert_eq!(switched.models, [max_tokens]);
    assert_eq!(chat.base_url, "https://api.deepseek.com");
    Ok(())
}

#[tokio::test]
async fn a_format_the_provider_does_not_list_is_rejected_and_changes_nothing()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.seed_defaults().await?;
    let custom = providers.create(new_provider("main")).await?;
    let preset = find_predefined(&providers.list().await, "deepseek")
        .ok_or("deepseek missing")?
        .id;
    let before = providers.list().await;

    for (id, api_format) in [
        (preset, ApiFormat::GoogleGenerativeAi),
        (custom.id, ApiFormat::AnthropicMessages),
    ] {
        let input = UpdateProviderInput {
            name: Some("Renamed".to_owned()),
            ..switch_to(api_format)
        };
        let Err(ProviderError::Invalid(violations)) = providers.update(id, input).await else {
            panic!("{api_format:?} was accepted");
        };
        assert_eq!(
            violations,
            [FieldViolation::new(
                Field::ProviderApiFormat,
                FieldRule::OutOfRange
            )]
        );
    }
    let same = providers
        .update(custom.id, switch_to(ApiFormat::OpenAiChatCompletions))
        .await?;

    assert_eq!(same, custom, "the active format is always accepted");
    assert_eq!(providers.list().await, before);
    Ok(())
}

#[tokio::test]
async fn bind_intersects_turn_params_and_handles_all_formats() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.seed_defaults().await?;
    let listed = providers.list().await;

    let openai = find_predefined(&listed, "openai").ok_or("openai missing")?;
    providers
        .update(openai.id, switch_to(ApiFormat::OpenAiChatCompletions))
        .await?;
    let mut overrides = HashMap::new();
    overrides.insert(
        "reasoning_effort".to_owned(),
        ParamValue::Str("max".to_owned()),
    );
    let bound = providers
        .bind(
            openai.id,
            "gpt-5.4",
            WebSearchMode::Off,
            &TurnParams::Explicit(overrides),
        )
        .await?;
    assert_eq!(bound.api_format, ApiFormat::OpenAiChatCompletions);
    assert!(bound.plan.tool_calling);
    assert!(bound.plan.thinking_enabled);
    assert!(!bound.plan.local_web_search);
    assert!(bound.plan.capabilities.developer_role);
    assert!(bound.plan.capabilities.stream_include_usage);
    assert!(bound.plan.capabilities.prompt_cache_key);
    assert_eq!(
        bound.plan.wire.reasoning_effort, None,
        "unsupported max effort stripped for gpt-5.4"
    );

    providers
        .update(openai.id, switch_to(ApiFormat::OpenAiResponses))
        .await?;
    let resp_default = providers
        .bind(
            openai.id,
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
    assert!(resp_default.plan.capabilities.encrypted_reasoning);
    assert!(resp_default.plan.capabilities.prompt_cache_key);
    let resp_wire = resp_default.plan.wire;
    assert_eq!(resp_wire.stream, Some(true));
    assert_eq!(resp_wire.store, Some(false));
    assert!(matches!(
        resp_wire.builtin_web_search,
        Some(BuiltinWebSearchWire::Openai { .. })
    ));

    let anth_provider = find_predefined(&listed, "anthropic").ok_or("anthropic preset missing")?;
    assert_eq!(
        anth_provider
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
            anth_provider.id,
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

    let gemini_provider = find_predefined(&listed, "google").ok_or("google preset missing")?;
    assert_eq!(
        gemini_provider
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
            gemini_provider.id,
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
        let p = find_predefined(&listed, slug).ok_or("preset missing")?;
        let b = providers
            .bind(p.id, model_id, WebSearchMode::Tool, &TurnParams::default())
            .await?;
        assert_eq!(b.api_format, expected_fmt);
        assert!(b.plan.tool_calling);
        assert!(b.plan.local_web_search);
        assert!(b.plan.local_web_fetch);
        let unlisted = providers
            .bind(
                p.id,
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

    let unlisted_openai = providers
        .bind(
            openai.id,
            "unlisted-openai",
            WebSearchMode::Tool,
            &TurnParams::default(),
        )
        .await;
    assert!(
        matches!(unlisted_openai, Err(ProviderError::ModelNotFound)),
        "a model openai does not list cannot be bound: {unlisted_openai:?}"
    );
    Ok(())
}

#[tokio::test]
async fn live_models_and_check_errors_are_reported() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let created = providers.create(new_provider("main")).await?;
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
    let fetched = providers.fetch_models(down.id).await;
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
        providers.fetch_models(Uuid::new_v4()).await,
        Err(ProviderError::NotFound)
    ));
    assert!(matches!(
        providers.check(created.id, " model-a ").await,
        Err(ProviderError::Check(_))
    ));
    assert!(matches!(
        providers.check(created.id, " unlisted ").await,
        Err(ProviderError::ModelNotFound)
    ));
    assert!(matches!(
        providers.check(Uuid::new_v4(), "model-a").await,
        Err(ProviderError::NotFound)
    ));
    Ok(())
}

#[tokio::test]
async fn an_api_key_is_stored_as_entered_and_reaches_the_endpoint_after_reopening()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let created = service(&dir)?.create(new_provider("main")).await?;

    let file: Value = serde_json::from_slice(&fs::read(dir.file())?)?;
    let fetched = service(&dir)?.fetch_models(created.id).await?;

    assert_eq!(file["providers"][0]["api_key"], "sk-original", "stored key");
    assert_eq!(
        fetched.last().map(String::as_str),
        Some("sk-original"),
        "endpoint key: {fetched:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_predefined_provider_dropped_from_the_catalog_is_hidden_and_unusable()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let retired = Uuid::new_v4();
    let file = json!({
        "providers": [{
            "id": retired,
            "source": "predefined",
            "identifier": "retired-preset",
            "name": "Retired",
            "api_key": "",
            "enabled": true,
            "active": {
                "api_format": "openai-chat-completions",
                "base_url": "https://retired.example.com",
                "api_path": "",
                "models_path": "",
                "models": [],
            },
            "inactive": [],
        }],
        "web_providers": [],
    });
    fs::write(dir.file(), file.to_string())?;
    let providers = service(&dir)?;

    let listed = providers.list().await;
    assert!(listed.iter().all(|view| view.id != retired), "{listed:?}");
    assert!(matches!(
        providers
            .bind(
                retired,
                "model-a",
                WebSearchMode::Tool,
                &TurnParams::default()
            )
            .await,
        Err(ProviderError::NotFound)
    ));
    assert!(matches!(
        providers.fetch_models(retired).await,
        Err(ProviderError::NotFound)
    ));
    assert!(matches!(
        providers
            .update(retired, UpdateProviderInput::default())
            .await,
        Err(ProviderError::NotFound)
    ));
    assert!(matches!(
        providers.reset(retired).await,
        Err(ProviderError::NotFound)
    ));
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
    let windows: Vec<_> = created.models.iter().map(|m| m.context_window).collect();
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
    let fetches = Arc::new(AtomicUsize::new(0));
    let providers = ProviderService::open(
        &dir.0,
        RegistryConnector {
            fetches: Arc::clone(&fetches),
            registry: Some(deepseek_registry()),
        },
    )?;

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
        built[0].capabilities.tools,
        "the defaults of the API format"
    );
    assert!(
        built[0].params.iter().any(|p| p.key == "max_tokens"),
        "the Anthropic defaults mount max_tokens: {:?}",
        built[0].params
    );
    assert_eq!(fetches.load(Ordering::SeqCst), 1, "one registry fetch");
    Ok(())
}

#[tokio::test]
async fn the_registry_is_fetched_once_per_ttl_and_a_failure_is_retried()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let fetches = Arc::new(AtomicUsize::new(0));
    let providers = ProviderService::open(
        &dir.0,
        RegistryConnector {
            fetches: Arc::clone(&fetches),
            registry: Some(deepseek_registry()),
        },
    )?;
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
        fetches.load(Ordering::SeqCst),
        1,
        "the cached registry serves the second call"
    );

    let offline_fetches = Arc::new(AtomicUsize::new(0));
    let offline = ProviderService::open(
        &dir.0,
        RegistryConnector {
            fetches: Arc::clone(&offline_fetches),
            registry: None,
        },
    )?;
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
        offline_fetches.load(Ordering::SeqCst),
        2,
        "a failed fetch is not cached"
    );
    Ok(())
}

#[tokio::test]
async fn concurrent_new_models_calls_share_one_registry_fetch() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let fetches = Arc::new(AtomicUsize::new(0));
    let providers = ProviderService::open(
        &dir.0,
        RegistryConnector {
            fetches: Arc::clone(&fetches),
            registry: Some(deepseek_registry()),
        },
    )?;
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
        fetches.load(Ordering::SeqCst),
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
    for identifier in ["zeta", "alpha", "mid"] {
        providers.create(new_provider(identifier)).await?;
    }

    let listed = service(&dir)?.list().await;

    assert_eq!(
        listed
            .iter()
            .map(|view| view.identifier.as_str())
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

    fs::create_dir(dir.staged())?;
    let seeded = providers.seed_defaults().await;
    assert!(
        matches!(seeded, Err(ProviderError::Store(_))),
        "seeding: {seeded:?}"
    );
    assert_eq!(providers.list().await, Vec::new(), "nothing seeded");
    assert_eq!(providers.list_web().await, Vec::new(), "nothing seeded");
    fs::remove_dir(dir.staged())?;
    providers.seed_defaults().await?;

    let custom = providers.create(new_provider("main")).await?;
    let preset = find_predefined(&providers.list().await, "deepseek")
        .ok_or("deepseek missing")?
        .id;
    let renamed = || UpdateProviderInput {
        name: Some("Renamed".to_owned()),
        ..Default::default()
    };
    providers.update(preset, renamed()).await?;
    let before = providers.list().await;

    fs::create_dir(dir.staged())?;
    let created = providers.create(new_provider("backup")).await;
    let updated = providers.update(custom.id, renamed()).await;
    let reset = providers.reset(preset).await;
    let deleted = providers.delete(custom.id).await;

    for (call, error) in [
        ("create", created.err()),
        ("update", updated.err()),
        ("reset", reset.err()),
        ("delete", deleted.err()),
    ] {
        assert!(
            matches!(error, Some(ProviderError::Store(_))),
            "{call}: {error:?}"
        );
    }
    assert_eq!(providers.list().await, before, "memory unchanged");

    fs::remove_dir(dir.staged())?;
    providers.create(new_provider("backup")).await?;
    providers.update(custom.id, renamed()).await?;
    providers.reset(preset).await?;
    providers.delete(custom.id).await?;
    Ok(())
}

#[tokio::test]
async fn concurrent_creates_and_updates_are_all_kept() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let target = providers.create(new_provider("target")).await?;

    let identifiers = ["a", "b", "c", "d"];
    let created = future::join_all(
        identifiers
            .iter()
            .map(|identifier| providers.create(new_provider(identifier))),
    );
    let updated = future::join_all(
        [
            UpdateProviderInput {
                name: Some("Renamed".to_owned()),
                ..Default::default()
            },
            UpdateProviderInput {
                base_url: Some("https://next.example.com".to_owned()),
                ..Default::default()
            },
            UpdateProviderInput {
                api_key: Some("sk-next".to_owned()),
                ..Default::default()
            },
            UpdateProviderInput {
                enabled: Some(false),
                ..Default::default()
            },
        ]
        .map(|input| providers.update(target.id, input)),
    );
    let (created, updated) = tokio::join!(created, updated);
    for result in created.into_iter().chain(updated) {
        result?;
    }

    let listed = providers.list().await;
    assert_eq!(listed.len(), 5, "every create is kept");
    assert_eq!(listed[0].name, "Renamed");
    assert_eq!(listed[0].base_url, "https://next.example.com");
    assert_eq!(listed[0].api_key, "sk-next");
    assert!(!listed[0].enabled);
    assert_eq!(service(&dir)?.list().await, listed, "the file holds them");
    Ok(())
}

#[tokio::test]
async fn concurrent_creates_of_one_identifier_store_one_provider() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;

    let results = future::join_all((0..4).map(|_| providers.create(new_provider("main")))).await;

    let taken = results
        .iter()
        .filter(|result| matches!(result, Err(ProviderError::IdentifierTaken)))
        .count();
    assert_eq!(taken, 3, "{results:?}");
    assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
    assert_eq!(providers.list().await.len(), 1);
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
async fn seeding_adds_only_missing_providers_and_keeps_edited_ones() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.seed_defaults().await?;
    let id = find_predefined(&providers.list().await, "deepseek")
        .ok_or("deepseek missing")?
        .id;
    providers
        .update(
            id,
            UpdateProviderInput {
                name: Some("DeepSeek Proxy".to_owned()),
                api_key: Some("sk-ds".to_owned()),
                enabled: Some(true),
                ..Default::default()
            },
        )
        .await?;
    let edited = providers.list().await;
    let edited_web = providers.list_web().await;

    let mut file: Value = serde_json::from_slice(&fs::read(dir.file())?)?;
    file["providers"]
        .as_array_mut()
        .ok_or("providers array")?
        .retain(|provider| provider["identifier"] != "google");
    file["web_providers"]
        .as_array_mut()
        .ok_or("web providers array")?
        .retain(|web| web["kind"] != "exa");
    fs::write(dir.file(), file.to_string())?;
    let reopened = service(&dir)?;
    reopened.seed_defaults().await?;

    let listed = reopened.list().await;
    let listed_web = reopened.list_web().await;
    let kept = |views: &[ProviderView]| {
        views
            .iter()
            .filter(|view| view.identifier != "google")
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(listed.len(), edited.len(), "google is added back");
    assert_eq!(kept(&listed), kept(&edited), "edited settings and keys");
    assert_eq!(listed_web.len(), 3, "exa is added back");
    assert_eq!(listed_web[0], edited_web[0]);
    assert_eq!(listed_web[2], edited_web[2]);
    assert_eq!(
        (listed_web[1].enabled, listed_web[1].search_rank),
        (false, 1)
    );

    let bytes = fs::read(dir.file())?;
    fs::create_dir(dir.staged())?;
    reopened.seed_defaults().await?;
    assert_eq!(fs::read(dir.file())?, bytes, "nothing left to write");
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
    let fetches = Arc::new(AtomicUsize::new(0));
    let connector = RegistryConnector {
        fetches: Arc::clone(&fetches),
        registry: Some(registry(base_url, &[(id, published)])),
    };
    let providers = ProviderService::open(&dir.0, connector)?;
    let built = providers
        .new_models(api_format, base_url, &[id.to_owned()])
        .await;
    let [model] = built.try_into().map_err(|_| "not one model")?;
    assert_eq!(
        validate_and_normalize_params(api_format, model.params.clone()),
        Ok(model.params.clone()),
        "{id}: the parameters can be saved as they are"
    );
    Ok((model, fetches.load(Ordering::SeqCst)))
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
    presets.seed_defaults().await?;
    let id = find_predefined(&presets.list().await, "deepseek")
        .ok_or("deepseek missing")?
        .id;
    let messages = presets
        .update(id, switch_to(ApiFormat::AnthropicMessages))
        .await?;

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
        ModelCapabilities {
            image_input: true,
            audio_input: true,
            stream_include_usage: true,
            always_replay_reasoning: true,
            ..Default::default()
        }
    );
    assert_eq!(
        messages.capabilities,
        ModelCapabilities {
            image_input: true,
            always_replay_reasoning: true,
            ..Default::default()
        },
        "the Messages API takes no audio"
    );
    assert_eq!(
        responses.capabilities,
        ModelCapabilities {
            image_input: true,
            inline_instructions: true,
            ..Default::default()
        },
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
                "kind": "int_range", "min": 1024, "max": 32_000, "default_value": 1024
            },
            "max_tokens": {
                "kind": "int_range", "min": 1, "max": 32_768, "default_value": 32_768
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

    assert!(responses.capabilities.encrypted_reasoning);
    assert!(
        !instant.capabilities.encrypted_reasoning,
        "a model that does not reason has nothing to encrypt"
    );
    assert_eq!(
        domains(&responses, &web_params)?,
        json!({ "web_search_context_size": {
            "kind": "enum", "values": ["low", "medium", "high"], "default_value": "medium"
        } })
    );
    assert!(chat.capabilities.developer_role);
    assert_eq!(
        domains(&chat, &web_params)?,
        json!({}),
        "only search models take web search options on Chat Completions"
    );
    assert!(glm.capabilities.glm_web_search && !glm.capabilities.developer_role);
    Ok(())
}

#[tokio::test]
async fn presets_mount_the_protocol_behavior_each_vendor_requires() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.seed_defaults().await?;
    let listed = providers.list().await;
    assert_eq!(
        listed
            .iter()
            .map(|view| view.identifier.as_str())
            .collect::<Vec<_>>(),
        ["openai", "anthropic", "google", "deepseek", "glm", "kimi"]
    );

    let mut seen = Vec::new();
    for preset in &listed {
        for &api_format in &preset.formats {
            let view = providers.update(preset.id, switch_to(api_format)).await?;
            for model in &view.models {
                let plan = providers
                    .bind(
                        preset.id,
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
                let caps = model.capabilities;
                if caps.always_replay_reasoning || caps.thinking_block_binding {
                    seen.push((api_format, model.id.clone(), caps.inline_instructions));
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
