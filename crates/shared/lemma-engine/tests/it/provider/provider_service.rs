//! Model provider flows against a migrated in-memory database.

use std::error::Error;

use lemma_engine::db;
use lemma_engine::model::{Adapter, ApiFormat, BoxEventStream, Connector, Endpoint, ModelError, ModelRequest};
use lemma_engine::provider::{
    CreateCustomInput, ProviderError, ProviderModel, ProviderService, ProviderSource, ProviderView, UpdateCustomInput,
    UpdatePredefinedInput,
};
use sqlx::SqlitePool;
use uuid::Uuid;

type TestResult = Result<(), Box<dyn Error>>;

/// Refuses every request, naming the endpoint it was bound to.
#[derive(Debug)]
struct BoundEndpoint(Endpoint);

impl Adapter for BoundEndpoint {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Err(ModelError::new(format!("refused at {} with {}", self.0.base_url, self.0.api_key)))
    }
}

/// Lists the endpoint details as model ids.
#[derive(Debug)]
struct EndpointConnector;

impl Connector for EndpointConnector {
    type Adapter = BoundEndpoint;

    fn connect(&self, endpoint: Endpoint) -> BoundEndpoint {
        BoundEndpoint(endpoint)
    }

    async fn list_models(&self, endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        if endpoint.base_url.contains("unreachable") {
            return Err(ModelError::new("connection refused".to_owned()));
        }
        Ok(vec![format!("{:?}", endpoint.api_format), endpoint.base_url, endpoint.models_path, endpoint.api_key])
    }
}

fn service(db: SqlitePool) -> ProviderService<EndpointConnector> {
    ProviderService::new(db, "test-secret-key", EndpointConnector)
}

fn models(ids: &[&str]) -> Vec<ProviderModel> {
    ids.iter().map(|id| ProviderModel { id: (*id).to_owned(), tool_calling: true }).collect()
}

fn new_provider(identifier: &str) -> CreateCustomInput {
    CreateCustomInput {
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

fn custom_identifiers(views: &[ProviderView]) -> Vec<&str> {
    views.iter().filter(|view| view.source == ProviderSource::Custom).map(|view| view.identifier.as_str()).collect()
}

fn deepseek(views: &[ProviderView]) -> Result<&ProviderView, Box<dyn Error>> {
    Ok(views.iter().find(|view| view.source == ProviderSource::Predefined).ok_or("DeepSeek missing")?)
}

#[tokio::test]
async fn custom_providers_are_created_with_valid_fields_and_deleted() -> TestResult {
    let providers = service(db::in_memory().await?);
    let main = providers.create_custom(new_provider("main")).await?;
    let with_url = |identifier: &str, base_url: &str| CreateCustomInput {
        base_url: base_url.to_owned(),
        ..new_provider(identifier)
    };
    let rejected = [
        (new_provider("main"), "provider identifier taken"),
        (new_provider("  "), "provider identifier invalid"),
        (new_provider("主要"), "provider identifier invalid"),
        (new_provider("main\u{7}"), "provider identifier invalid"),
        (new_provider("main\u{7f}"), "provider identifier invalid"),
        (with_url("blank", " / "), "provider fields required"),
        (with_url("ftp", "ftp://files.example.com"), "provider base url invalid"),
        (with_url("bare", "api.example.com"), "provider base url invalid"),
        (with_url("scheme", " https:// "), "provider base url invalid"),
        (with_url("space", "https://api.example.com/v1 beta"), "provider base url invalid"),
        (with_url("upper", "HTTPS://api.example.com"), "provider base url invalid"),
        (with_url("slashes", "https:///"), "provider base url invalid"),
    ];
    for (input, expected) in rejected {
        let identifier = input.identifier.clone();
        let created = providers.create_custom(input).await.map(|view| view.id).map_err(|e| e.to_string());
        assert_eq!(created, Err(expected.to_owned()), "{identifier:?}");
    }
    let printable = providers.create_custom(with_url(" my provider~ ", " http://localhost:11434/ ")).await?;
    let unnamed = CreateCustomInput { name: " ".to_owned(), api_key: String::new(), ..new_provider(" local ") };
    let unnamed = providers.create_custom(unnamed).await?;
    let unnamed_key = providers.bind(unnamed.id, "model-a", None).await?.adapter.0.api_key;

    let stored = ProviderView {
        id: main.id,
        source: ProviderSource::Custom,
        identifier: "main".to_owned(),
        name: "Main".to_owned(),
        api_format: ApiFormat::OpenAiCompatible,
        api_formats: Vec::new(),
        base_url: "https://api.example.com/v1".to_owned(),
        api_path: "/chat".to_owned(),
        models_path: "/models".to_owned(),
        models: models(&["model-a"]),
        api_key: "sk-original".to_owned(),
        enabled: true,
    };
    assert_eq!(main, stored, "created view");
    assert_eq!(
        (printable.identifier.as_str(), printable.base_url.as_str()),
        ("my provider~", "http://localhost:11434")
    );
    assert_eq!(
        (unnamed.name.as_str(), unnamed.api_key.as_str(), unnamed_key.as_str()),
        ("local", "", ""),
        "unnamed and keyless"
    );
    assert_eq!(custom_identifiers(&providers.list().await?), ["main", "my provider~", "local"], "only valid providers");

    providers.delete_custom(printable.id).await?;
    let again = providers.delete_custom(printable.id).await;
    assert!(matches!(again, Err(ProviderError::NotFound)), "second delete: {again:?}");
    assert_eq!(custom_identifiers(&providers.list().await?), ["main", "local"], "delete removes only its target");
    Ok(())
}

#[tokio::test]
async fn custom_provider_updates_change_only_the_given_fields() -> TestResult {
    let providers = service(db::in_memory().await?);
    let before = providers.create_custom(new_provider("main")).await?;
    let update = |input: UpdateCustomInput| providers.update_custom(before.id, input);

    let toggled =
        update(UpdateCustomInput { enabled: Some(false), models: Some(models(&["model-b"])), ..Default::default() })
            .await?;
    let rekeyed = update(UpdateCustomInput { api_key: Some("sk-replaced".to_owned()), ..Default::default() }).await?;
    let bound_key = providers.bind(before.id, "model-b", None).await?.adapter.0.api_key;
    let mut rejected = Vec::new();
    for base_url in ["ftp://files.example.com", "https:///", " / "] {
        let input = UpdateCustomInput {
            name: Some("Ignored".to_owned()),
            base_url: Some(base_url.to_owned()),
            ..Default::default()
        };
        rejected.push(update(input).await.map(|view| view.id).map_err(|e| e.to_string()));
    }
    let untouched = update(UpdateCustomInput::default()).await?;
    let renamed = update(UpdateCustomInput {
        name: Some("  Primary  ".to_owned()),
        base_url: Some(" https://next.example.com/v2/ ".to_owned()),
        api_path: Some(" /v2/chat ".to_owned()),
        models_path: Some(" /v2/models ".to_owned()),
        ..Default::default()
    })
    .await?;
    let blank_name = update(UpdateCustomInput { name: Some("   ".to_owned()), ..Default::default() }).await?;
    let missing = providers.update_custom(Uuid::new_v4(), UpdateCustomInput::default()).await;

    let disabled = ProviderView { enabled: false, models: models(&["model-b"]), ..before.clone() };
    assert_eq!(toggled, disabled, "only the enabled flag and models change");
    assert_eq!(rekeyed, ProviderView { api_key: "sk-replaced".to_owned(), ..disabled }, "only the key changes");
    assert_eq!(bound_key, "sk-replaced", "the adapter opens the new key");
    let base_url_errors = ["provider base url invalid", "provider base url invalid", "provider fields required"];
    assert_eq!(rejected, base_url_errors.map(|e| Err(e.to_owned())), "invalid base URLs");
    assert_eq!(untouched, rekeyed, "rejected and empty updates write nothing");
    let trimmed =
        (renamed.name.as_str(), renamed.base_url.as_str(), renamed.api_path.as_str(), renamed.models_path.as_str());
    assert_eq!(trimmed, ("Primary", "https://next.example.com/v2", "/v2/chat", "/v2/models"), "trimmed fields");
    assert_eq!(
        (blank_name.name.as_str(), blank_name.base_url),
        ("main", renamed.base_url),
        "a blank name stores the identifier"
    );
    assert!(matches!(missing, Err(ProviderError::NotFound)), "missing provider: {missing:?}");
    Ok(())
}

#[tokio::test]
async fn deepseek_is_seeded_once_and_updated_within_its_catalog() -> TestResult {
    let db = db::in_memory().await?;
    let providers = service(db.clone());
    let custom = providers.create_custom(new_provider("deepseek")).await?;
    let listed = providers.list().await?;
    let id = deepseek(&listed)?.id;

    assert_eq!(providers.list().await?, listed, "idempotent seed");
    let seeded = ProviderView {
        id,
        source: ProviderSource::Predefined,
        identifier: "deepseek".to_owned(),
        name: "DeepSeek".to_owned(),
        api_format: ApiFormat::Anthropic,
        api_formats: vec![ApiFormat::Anthropic, ApiFormat::OpenAiCompatible],
        base_url: String::new(),
        api_path: String::new(),
        models_path: String::new(),
        models: models(&["deepseek-flash", "deepseek-v4-pro"]),
        api_key: String::new(),
        enabled: false,
    };
    assert_eq!(listed, [seeded.clone(), custom], "predefined first, beside a custom deepseek");

    let patch = |api_key: Option<&str>, enabled, default_api_format| UpdatePredefinedInput {
        api_key: api_key.map(str::to_owned),
        enabled,
        default_api_format,
    };
    let updates = [
        (patch(None, None, None), Ok((false, "", ApiFormat::Anthropic))),
        (patch(None, Some(true), None), Err("provider key required")),
        (patch(None, None, Some(ApiFormat::Gemini)), Err("api format invalid")),
        (
            patch(Some("sk-deepseek"), Some(true), Some(ApiFormat::OpenAiCompatible)),
            Ok((true, "sk-deepseek", ApiFormat::OpenAiCompatible)),
        ),
        (patch(Some(""), None, None), Err("provider key required")),
        (patch(None, None, Some(ApiFormat::Anthropic)), Ok((true, "sk-deepseek", ApiFormat::Anthropic))),
    ];
    for (input, expected) in updates {
        let label = format!("{input:?}");
        let updated = providers.update_predefined(id, input).await;
        let updated =
            updated.as_ref().map(|v| (v.enabled, v.api_key.as_str(), v.api_format)).map_err(ToString::to_string);
        assert_eq!(updated, expected.map_err(str::to_owned), "{label}");
    }
    let main = providers.create_custom(new_provider("main")).await?;
    let wrong_source = [
        providers.update_custom(id, UpdateCustomInput::default()).await.err(),
        providers.delete_custom(id).await.err(),
        providers.fetch_models(id).await.err(),
        providers.update_predefined(main.id, UpdatePredefinedInput::default()).await.err(),
    ];
    for failure in wrong_source {
        assert!(matches!(failure, Some(ProviderError::NotFound)), "operation on the other source: {failure:?}");
    }

    providers.update_predefined(id, patch(None, Some(false), None)).await?;
    let racing = tokio::join!(
        providers.update_predefined(id, patch(None, Some(true), None)),
        providers.update_predefined(id, patch(Some(""), None, None)),
    );
    let after = providers.list().await?;
    let after = deepseek(&after)?;
    assert!(!after.enabled || !after.api_key.is_empty(), "never enabled without a key: {after:?} after {racing:?}");
    if after.enabled {
        providers.update_predefined(id, patch(None, Some(false), None)).await?;
    }
    let cleared = providers.update_predefined(id, patch(Some(""), None, None)).await?;
    assert_eq!((cleared.enabled, cleared.api_key.as_str()), (false, ""), "clearing the key disables the provider");

    sqlx::query("UPDATE providers SET identifier = 'retired' WHERE id = ?").bind(id).execute(&db).await?;
    let reseeded = providers.list().await?;
    assert!(reseeded.iter().all(|view| view.id != id), "a provider the catalog no longer has is hidden");
    assert_eq!(deepseek(&reseeded)?.identifier, "deepseek", "the catalog entry is seeded again");
    Ok(())
}

#[tokio::test]
async fn bindings_models_and_checks_use_the_stored_endpoint() -> TestResult {
    let db = db::in_memory().await?;
    let providers = service(db.clone());
    let silent = vec![ProviderModel { id: "model-a".to_owned(), tool_calling: false }];
    let anthropic = CreateCustomInput { api_format: ApiFormat::Anthropic, models: silent, ..new_provider("main") };
    let custom = providers.create_custom(anthropic).await?;
    let down = CreateCustomInput { base_url: "https://unreachable.example/".to_owned(), ..new_provider("down") };
    let down = providers.create_custom(down).await?;
    let listed = providers.list().await?;
    let deepseek = deepseek(&listed)?.id;

    let bound = providers.bind(custom.id, "model-a", Some(ApiFormat::OpenAiCompatible)).await?;
    let absent = providers.bind(custom.id, "absent", Some(ApiFormat::Gemini)).await?;
    let followed = providers.bind(deepseek, "deepseek-flash", Some(ApiFormat::OpenAiCompatible)).await?;
    let fallback = providers.bind(deepseek, "deepseek-flash", Some(ApiFormat::Gemini)).await?;
    let unlisted = providers.bind(deepseek, "absent", None).await?;

    let endpoint = &bound.adapter.0;
    let details = (endpoint.api_format, endpoint.base_url.as_str(), endpoint.api_key.as_str());
    assert_eq!(details, (ApiFormat::Anthropic, "https://api.example.com/v1", "sk-original"), "custom endpoint");
    assert_eq!((endpoint.api_path.as_str(), endpoint.models_path.as_str()), ("/chat", "/models"), "custom paths");
    assert_eq!((bound.api_format, bound.tool_calling, absent.tool_calling), (ApiFormat::Anthropic, false, true));
    assert_eq!(followed.api_format, ApiFormat::OpenAiCompatible, "a served previous format is kept");
    let fallback_endpoint = (fallback.api_format, fallback.adapter.0.base_url.as_str());
    assert_eq!(fallback_endpoint, (ApiFormat::Anthropic, "https://api.deepseek.com/anthropic"), "default format");
    assert!(followed.tool_calling && unlisted.tool_calling, "catalog and unlisted models call tools");

    let stored = vec![
        "OpenAiCompatible".to_owned(),
        "https://api.example.com/v1".to_owned(),
        "/models".to_owned(),
        "sk-original".to_owned(),
    ];
    let main = providers.create_custom(new_provider("plain")).await?;
    assert_eq!(providers.fetch_models(main.id).await?, stored, "the model list uses the stored endpoint");
    let predefined_key = UpdatePredefinedInput {
        api_key: Some("sk-deepseek".to_owned()),
        default_api_format: Some(ApiFormat::OpenAiCompatible),
        ..Default::default()
    };
    providers.update_predefined(deepseek, predefined_key).await?;
    let failures = [
        (providers.fetch_models(down.id).await, "fetch models: connection refused"),
        (providers.fetch_models(Uuid::new_v4()).await, "provider not found"),
        (providers.bind(Uuid::new_v4(), "model-a", None).await.map(|_| Vec::new()), "provider not found"),
        (
            providers.check(main.id, " model-a ").await.map(|()| Vec::new()),
            "check: refused at https://api.example.com/v1 with sk-original",
        ),
        (
            providers.check(deepseek, "deepseek-flash").await.map(|()| Vec::new()),
            "check: refused at https://api.deepseek.com with sk-deepseek",
        ),
        (providers.check(Uuid::new_v4(), "model-a").await.map(|()| Vec::new()), "provider not found"),
    ];
    for (outcome, expected) in failures {
        assert_eq!(outcome.map_err(|e| e.to_string()), Err(expected.to_owned()));
    }

    let rotated = ProviderService::new(db.clone(), "rotated", EndpointConnector);
    let mut crypto = vec![
        (rotated.bind(main.id, "model-a", None).await.err(), "crypto: decrypt failed"),
        (rotated.list().await.err(), "crypto: decrypt failed"),
    ];
    sqlx::query("UPDATE providers SET api_key = 'not sealed'").execute(&db).await?;
    crypto.push((providers.bind(main.id, "model-a", None).await.err(), "crypto: invalid sealed key encoding"));
    crypto.push((providers.list().await.err(), "crypto: invalid sealed key encoding"));
    for (failure, expected) in crypto {
        assert_eq!(failure.map(|e| e.to_string()), Some(expected.to_owned()));
    }
    let debug = format!("{providers:?}");
    assert!(debug.starts_with("ProviderService") && !debug.contains("test-secret-key"), "{debug}");
    Ok(())
}

#[tokio::test]
async fn store_failures_and_corrupt_rows_are_store_errors() -> TestResult {
    let db = db::in_memory().await?;
    let providers = service(db.clone());
    let created = providers.create_custom(new_provider("main")).await?;
    let id = created.id;
    sqlx::query("UPDATE providers SET api_format = 'bogus' WHERE id = ?").bind(id).execute(&db).await?;
    let mut failures = vec![
        ("list a corrupt format", providers.list().await.err()),
        ("bind a corrupt format", providers.bind(id, "model-a", None).await.err()),
        ("update a corrupt format", providers.update_custom(id, UpdateCustomInput::default()).await.err()),
    ];
    sqlx::query("UPDATE providers SET api_format = 'openai', source = 'bogus' WHERE id = ?")
        .bind(id)
        .execute(&db)
        .await?;
    failures.push(("list a corrupt source", providers.list().await.err()));

    sqlx::query("DROP TABLE providers").execute(&db).await?;
    let disable = UpdateCustomInput { enabled: Some(false), ..Default::default() };
    failures.extend([
        ("list", providers.list().await.err()),
        ("create", providers.create_custom(new_provider("main")).await.err()),
        ("update", providers.update_custom(id, disable).await.err()),
        ("empty update", providers.update_custom(id, UpdateCustomInput::default()).await.err()),
        ("predefined update", providers.update_predefined(id, UpdatePredefinedInput::default()).await.err()),
        ("bind", providers.bind(id, "model-a", None).await.err()),
        ("fetch models", providers.fetch_models(id).await.err()),
        ("check", providers.check(id, "model-a").await.err()),
        ("delete", providers.delete_custom(id).await.err()),
    ]);
    for (operation, failure) in failures {
        assert!(matches!(failure, Some(ProviderError::Store(_))), "{operation}: {failure:?}");
    }
    Ok(())
}
