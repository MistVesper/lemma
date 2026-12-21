//! Provider flows against a migrated database.

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use lemma_core::failure;
use lemma_core::{
    Adapter, ApiFormat, BoxEventStream, BuiltinWebSearchWire, Connector, ContextWindowRegistry,
    Endpoint, ModelCapabilities, ModelError, ModelRequest, ParamDomain, ParamSpec, ParamValue,
    RegistryProvider, TurnParams, WebSearchMode,
};
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::FieldViolation;
use lemma_proto::lemma::v1::field_violation::{Field, Rule};
use lemma_store::crypto::CryptoError;
use lemma_store::db::{self, DbPool};
use lemma_store::provider::{
    CreateProviderInput, ProviderError, ProviderModel, ProviderService, ProviderSource,
    ProviderView, UpdateProviderInput,
};
use tokio::task;
use uuid::Uuid;

#[derive(Debug)]
struct BoundEndpoint(Endpoint);

impl Adapter for BoundEndpoint {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Err(ModelError::new(failure::unavailable(
            v1::unavailable::Reason::ProviderUnreachable,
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
            return Err(ModelError::new(failure::unavailable(
                v1::unavailable::Reason::ProviderUnreachable,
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

    async fn fetch_context_windows(&self) -> Result<ContextWindowRegistry, ModelError> {
        Err(ModelError::new(failure::unavailable(
            v1::unavailable::Reason::ProviderUnreachable,
            "models.dev unreachable".to_owned(),
        )))
    }
}

#[derive(Debug)]
struct RegistryConnector {
    fetches: Arc<AtomicUsize>,
    registry: Option<ContextWindowRegistry>,
}

impl Connector for RegistryConnector {
    type Adapter = BoundEndpoint;

    fn connect(&self, endpoint: Endpoint) -> BoundEndpoint {
        BoundEndpoint(endpoint)
    }

    async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        Ok(Vec::new())
    }

    async fn fetch_context_windows(&self) -> Result<ContextWindowRegistry, ModelError> {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        task::yield_now().await;
        self.registry.clone().ok_or_else(|| {
            ModelError::new(failure::unavailable(
                v1::unavailable::Reason::ProviderUnreachable,
                "models.dev unreachable".to_owned(),
            ))
        })
    }
}

fn deepseek_registry() -> ContextWindowRegistry {
    ContextWindowRegistry {
        providers: vec![RegistryProvider {
            api_url: "https://api.deepseek.com".to_owned(),
            context_windows: HashMap::from([("deepseek-chat".to_owned(), 128_000)]),
        }],
    }
}

fn service(db: DbPool) -> ProviderService<EndpointConnector> {
    ProviderService::new(db, "test-secret-key", EndpointConnector)
}

fn models(ids: &[&str]) -> Vec<ProviderModel> {
    ids.iter()
        .map(|id| ProviderModel::new(id, ApiFormat::OpenAiCompatible, 128_000))
        .collect()
}

fn violation(
    field: Field,
    rule: Rule,
    model_index: Option<u32>,
    param_key: &str,
) -> FieldViolation {
    FieldViolation {
        field: field.into(),
        rule: rule.into(),
        model_index,
        param_key: param_key.to_owned(),
        ..Default::default()
    }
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
        api_format: ApiFormat::OpenAiCompatible,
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
    let db = db::in_memory().await?;
    let providers = service(db);
    providers.create(new_provider("main")).await?;

    let duplicate = providers.create(new_provider("main")).await;
    let other_identifier = providers.create(new_provider("backup")).await;

    assert!(
        matches!(duplicate, Err(ProviderError::IdentifierTaken)),
        "duplicate custom identifier: {duplicate:?}"
    );
    assert!(
        other_identifier.is_ok(),
        "other identifier: {other_identifier:?}"
    );
    Ok(())
}

#[tokio::test]
async fn update_changes_only_the_given_fields() -> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let providers = service(db);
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
            WebSearchMode::Unspecified,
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
    let db = db::in_memory().await?;
    let providers = service(db);
    let doomed = providers.create(new_provider("main")).await?;
    let kept = providers.create(new_provider("backup")).await?;

    providers.delete(doomed.id).await?;
    let again = providers.delete(doomed.id).await;
    let listed = providers.list().await?;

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
    let db = db::in_memory().await?;
    let providers = service(db);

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
            vec![violation(Field::ProviderBaseUrl, Rule::Malformed, None, "")],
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
        vec![violation(
            Field::ProviderIdentifier,
            Rule::Required,
            None,
            ""
        )]
    );
    for malformed in [non_ascii, control, delete] {
        assert_eq!(
            violations(malformed.err()),
            vec![violation(
                Field::ProviderIdentifier,
                Rule::Malformed,
                None,
                ""
            )]
        );
    }
    assert_eq!(
        violations(no_base_url.err()),
        vec![violation(Field::ProviderBaseUrl, Rule::Required, None, "")]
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
    let db = db::in_memory().await?;
    let providers = service(db);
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
                models: Some(vec![ProviderModel::new(
                    "   ",
                    ApiFormat::OpenAiCompatible,
                    128_000,
                )]),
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
                    ..ProviderModel::new("m-1", ApiFormat::OpenAiCompatible, 128_000)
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
                    ..ProviderModel::new("m-1", ApiFormat::OpenAiCompatible, 128_000)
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
                    context_window: 128_000,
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
        vec![violation(Field::ProviderBaseUrl, Rule::Malformed, None, "")]
    );
    assert_eq!(
        violations(empty.err()),
        vec![violation(Field::ProviderBaseUrl, Rule::Required, None, "")]
    );
    assert_eq!(
        violations(blank_model.err()),
        vec![violation(Field::ModelId, Rule::Required, Some(0), "")]
    );
    assert!(matches!(
        foreign_param,
        Err(ProviderError::ModelParamsInvalid(_))
    ));
    assert_eq!(
        violations(nan_param.err()),
        vec![violation(
            Field::ModelParam,
            Rule::OutOfRange,
            Some(0),
            "temperature"
        )]
    );
    assert_eq!(normalized.name, "main");
    assert_eq!(normalized.models[0].id, "m-1");
    assert_eq!(normalized.models[0].name, "m-1");
    assert_eq!(normalized.models[0].context_window, 128_000);
    assert_eq!(normalized.models[0].vendor, "openai");
    assert_eq!(normalized.models[0].release_date, "2026-05-01");
    assert_eq!(normalized.models[0].params.len(), 1);
    assert_eq!(
        providers.api_format(before.id).await?,
        ApiFormat::OpenAiCompatible
    );
    Ok(())
}

#[tokio::test]
async fn predefined_providers_seed_explicitly_edit_track_dirty_state_and_reset()
-> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let providers = service(db);
    let custom = providers.create(new_provider("deepseek-chat")).await?;

    let unseeded = providers.list().await?;
    assert_eq!(
        unseeded.len(),
        1,
        "list() does not seed predefined providers on read path"
    );

    providers.seed_defaults().await?;
    let first = providers.list().await?;
    providers.seed_defaults().await?;
    let second = providers.list().await?;
    assert_eq!(second, first, "idempotent seeding");

    let ds = find_predefined(&first, "deepseek-chat").ok_or("deepseek-chat missing")?;
    assert_eq!(ds.vendor, "deepseek");
    assert_eq!(ds.name, "DeepSeek (Chat Completions)");
    assert_eq!(ds.api_format, ApiFormat::OpenAiCompatible);
    assert_eq!(ds.base_url, "https://api.deepseek.com");
    assert!(!ds.enabled);
    assert!(!ds.preset_modified);
    assert_eq!(custom_views(&first)[0].id, custom.id);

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
        vec![violation(Field::ProviderBaseUrl, Rule::Malformed, None, "")]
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
        ["openai", "https://proxy.example.com/v1", "", "sk-ds"]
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
    assert_eq!(reset.name, "DeepSeek (Chat Completions)");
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
    assert_eq!(blank_name.name, "DeepSeek (Chat Completions)");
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

#[tokio::test]
async fn bind_intersects_turn_params_and_handles_all_formats() -> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let providers = service(db);
    providers.seed_defaults().await?;
    let listed = providers.list().await?;

    let openai = find_predefined(&listed, "openai-chat").ok_or("openai-chat missing")?;
    let mut overrides = BTreeMap::new();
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
    assert_eq!(bound.api_format, ApiFormat::OpenAiCompatible);
    assert!(bound.plan.tool_calling);
    assert!(bound.plan.thinking_enabled);
    assert!(!bound.plan.local_web_search);
    assert!(bound.plan.capabilities.developer_role);
    assert!(bound.plan.capabilities.stream_include_usage);
    assert!(bound.plan.capabilities.prompt_cache_key);
    assert_eq!(
        bound.plan.step_params.for_step(0).reasoning_effort,
        None,
        "unsupported max effort stripped for gpt-5.4"
    );

    let responses =
        find_predefined(&listed, "openai-responses").ok_or("openai-responses missing")?;
    let resp_default = providers
        .bind(
            responses.id,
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
    let resp_wire = resp_default.plan.step_params.for_step(0);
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
    assert_eq!(anth_default.api_format, ApiFormat::Anthropic);
    assert!(anth_default.plan.tool_calling);
    assert!(anth_default.plan.thinking_enabled);
    assert!(!anth_default.plan.local_web_search);
    assert!(
        anth_default.plan.local_web_fetch,
        "Claude web_search_20250305 has no built-in fetch"
    );
    let anth_wire = anth_default.plan.step_params.for_step(0);
    assert_eq!(anth_wire.stream, Some(true));
    assert_eq!(anth_wire.max_tokens, Some(128_000));
    assert!(matches!(
        anth_wire.builtin_web_search,
        Some(BuiltinWebSearchWire::Anthropic { .. })
    ));

    let gemini_provider = find_predefined(&listed, "gemini").ok_or("gemini preset missing")?;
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
    assert_eq!(gem_default.api_format, ApiFormat::Gemini);
    assert!(gem_default.plan.tool_calling);
    assert!(gem_default.plan.thinking_enabled);
    assert!(!gem_default.plan.local_web_search);
    assert!(!gem_default.plan.local_web_fetch);
    let gem_wire = gem_default.plan.step_params.for_step(0);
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
        ("openai-responses", "gpt-5.4", ApiFormat::OpenAiResponses),
        ("anthropic", "claude-sonnet-5-5", ApiFormat::Anthropic),
        ("gemini", "gemini-4-carbon", ApiFormat::Gemini),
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
                WebSearchMode::Unspecified,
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
            WebSearchMode::Unspecified,
            &TurnParams::default(),
        )
        .await;
    assert!(
        matches!(unlisted_openai, Err(ProviderError::ModelNotFound)),
        "a model openai-chat does not list cannot be bound: {unlisted_openai:?}"
    );
    Ok(())
}

#[tokio::test]
async fn live_models_checks_crypto_and_store_errors_are_reported() -> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let providers = service(db.clone());
    let created = providers.create(new_provider("main")).await?;
    let down = providers
        .create(CreateProviderInput {
            base_url: "https://unreachable.example/".to_owned(),
            ..new_provider("down")
        })
        .await?;

    assert!(
        format!("{providers:?}").starts_with("ProviderService")
            && !format!("{providers:?}").contains("test-secret-key")
    );
    let fetched = providers.fetch_models(down.id).await;
    let Err(ProviderError::Fetch(classified)) = fetched else {
        panic!("an unreachable endpoint fails the model list: {fetched:?}");
    };
    assert_eq!(
        classified,
        failure::unavailable(
            v1::unavailable::Reason::ProviderUnreachable,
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

    let rotated = ProviderService::new(db.clone(), "rotated", EndpointConnector);
    assert!(matches!(
        rotated
            .bind(
                created.id,
                "model-a",
                WebSearchMode::Unspecified,
                &TurnParams::default()
            )
            .await,
        Err(ProviderError::KeyUnreadable(CryptoError::Decrypt))
    ));
    assert!(matches!(
        rotated.list().await,
        Err(ProviderError::KeyUnreadable(CryptoError::Decrypt))
    ));

    sqlx::query("UPDATE providers SET api_format = 'bogus' WHERE id = ?")
        .bind(created.id)
        .execute(db.pool())
        .await?;
    assert!(matches!(
        providers.list().await,
        Err(ProviderError::Store(_))
    ));
    assert!(matches!(
        providers
            .update(created.id, UpdateProviderInput::default())
            .await,
        Err(ProviderError::Store(_))
    ));

    sqlx::query("DROP TABLE providers")
        .execute(db.pool())
        .await?;
    assert!(matches!(
        providers.create(new_provider("x")).await,
        Err(ProviderError::Store(_))
    ));
    assert!(matches!(
        providers.delete(created.id).await,
        Err(ProviderError::Store(_))
    ));
    assert!(matches!(
        providers.seed_defaults().await,
        Err(ProviderError::Store(_))
    ));
    assert!(matches!(
        providers.reset(created.id).await,
        Err(ProviderError::Store(_))
    ));
    assert!(matches!(
        providers.api_format(created.id).await,
        Err(ProviderError::Store(_))
    ));
    Ok(())
}

#[tokio::test]
async fn a_predefined_provider_dropped_from_the_catalog_is_hidden_and_unusable()
-> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let providers = service(db.clone());
    let retired = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO providers (
             id, api_format, source, identifier, name, base_url,
             api_key, api_path, models_path, models, enabled, created_at
         )
         VALUES (?, 'openai', 'predefined', 'retired-preset', 'Retired',
                 'https://retired.example.com', '', '', '', '[]', 1, '2026-01-01T00:00:00Z')",
    )
    .bind(retired)
    .execute(db.pool())
    .await?;

    let listed = providers.list().await?;
    assert!(listed.iter().all(|view| view.id != retired), "{listed:?}");
    assert!(matches!(
        providers
            .bind(
                retired,
                "model-a",
                WebSearchMode::Unspecified,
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
async fn a_model_without_a_context_window_names_its_row() -> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let providers = service(db);

    let rejected = providers
        .create(CreateProviderInput {
            models: vec![
                ProviderModel::new("m-1", ApiFormat::OpenAiCompatible, 128_000),
                ProviderModel::new("m-2", ApiFormat::OpenAiCompatible, 0),
            ],
            ..new_provider("main")
        })
        .await;

    assert_eq!(
        violations(rejected.err()),
        vec![violation(
            Field::ModelContextWindow,
            Rule::Required,
            Some(1),
            ""
        )]
    );
    Ok(())
}

#[tokio::test]
async fn new_models_carry_the_published_window_and_default_the_rest() -> Result<(), Box<dyn Error>>
{
    let db = db::in_memory().await?;
    let fetches = Arc::new(AtomicUsize::new(0));
    let providers = ProviderService::new(
        db,
        "test-secret-key",
        RegistryConnector {
            fetches: Arc::clone(&fetches),
            registry: Some(deepseek_registry()),
        },
    );

    let built = providers
        .new_models(
            ApiFormat::Anthropic,
            "https://api.deepseek.com/anthropic",
            &["deepseek-chat".to_owned(), "unknown-model".to_owned()],
        )
        .await;

    assert_eq!(
        built.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
        ["deepseek-chat", "unknown-model"],
        "one model per requested id, in request order"
    );
    assert_eq!(built[0].context_window, 128_000, "models.dev window");
    assert_eq!(built[1].context_window, 1_000_000, "default window");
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
    let db = db::in_memory().await?;
    let fetches = Arc::new(AtomicUsize::new(0));
    let providers = ProviderService::new(
        db.clone(),
        "test-secret-key",
        RegistryConnector {
            fetches: Arc::clone(&fetches),
            registry: Some(deepseek_registry()),
        },
    );
    let ids = ["deepseek-chat".to_owned()];

    let first = providers
        .new_models(
            ApiFormat::OpenAiCompatible,
            "https://api.deepseek.com",
            &ids,
        )
        .await;
    let cached = providers
        .new_models(
            ApiFormat::OpenAiCompatible,
            "https://api.deepseek.com",
            &ids,
        )
        .await;
    assert_eq!(first[0].context_window, 128_000, "published window");
    assert_eq!(cached[0].context_window, 128_000, "cached window");
    assert_eq!(
        fetches.load(Ordering::SeqCst),
        1,
        "the cached registry serves the second call"
    );

    let offline_fetches = Arc::new(AtomicUsize::new(0));
    let offline = ProviderService::new(
        db,
        "test-secret-key",
        RegistryConnector {
            fetches: Arc::clone(&offline_fetches),
            registry: None,
        },
    );
    let built = offline
        .new_models(
            ApiFormat::OpenAiCompatible,
            "https://api.deepseek.com",
            &ids,
        )
        .await;
    let retried = offline
        .new_models(
            ApiFormat::OpenAiCompatible,
            "https://api.deepseek.com",
            &ids,
        )
        .await;

    assert_eq!(built[0].context_window, 1_000_000, "default window");
    assert_eq!(retried[0].context_window, 1_000_000, "default window");
    assert_eq!(
        offline_fetches.load(Ordering::SeqCst),
        2,
        "a failed fetch is not cached"
    );
    Ok(())
}

#[tokio::test]
async fn concurrent_new_models_calls_share_one_registry_fetch() -> Result<(), Box<dyn Error>> {
    let db = db::in_memory().await?;
    let fetches = Arc::new(AtomicUsize::new(0));
    let providers = ProviderService::new(
        db,
        "test-secret-key",
        RegistryConnector {
            fetches: Arc::clone(&fetches),
            registry: Some(deepseek_registry()),
        },
    );
    let ids = ["deepseek-chat".to_owned()];

    let (first, second) = tokio::join!(
        providers.new_models(
            ApiFormat::OpenAiCompatible,
            "https://api.deepseek.com",
            &ids
        ),
        providers.new_models(
            ApiFormat::OpenAiCompatible,
            "https://api.deepseek.com",
            &ids
        ),
    );

    assert_eq!(
        fetches.load(Ordering::SeqCst),
        1,
        "concurrent callers wait on one fetch"
    );
    assert_eq!(first[0].context_window, 128_000, "published window");
    assert_eq!(second[0].context_window, 128_000, "published window");
    Ok(())
}
