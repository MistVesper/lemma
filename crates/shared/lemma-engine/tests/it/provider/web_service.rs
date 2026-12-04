//! Web provider storage, ordering, and backend resolution.

use std::error::Error;

use lemma_engine::db;
use lemma_engine::model::{Adapter, BoxEventStream, Connector, Endpoint, ModelError, ModelRequest};
use lemma_engine::provider::{
    ProviderError, ProviderService, UpdateWebInput, WebBackend, WebFunction, WebProviderKind, WebProviderView,
};
use sqlx::SqlitePool;
use uuid::Uuid;

type TestResult = Result<(), Box<dyn Error>>;

#[derive(Debug)]
struct NoAdapter;

impl Adapter for NoAdapter {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Err(ModelError::new("no model".to_owned()))
    }
}

#[derive(Debug)]
struct NoConnector;

impl Connector for NoConnector {
    type Adapter = NoAdapter;

    fn connect(&self, _endpoint: Endpoint) -> NoAdapter {
        NoAdapter
    }

    async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        Ok(Vec::new())
    }
}

fn service(db: SqlitePool) -> ProviderService<NoConnector> {
    ProviderService::new(db, "test-secret-key", NoConnector)
}

fn patch(api_key: Option<&str>, enabled: Option<bool>) -> UpdateWebInput {
    UpdateWebInput { api_key: api_key.map(str::to_owned), enabled }
}

async fn web_id(providers: &ProviderService<NoConnector>, kind: WebProviderKind) -> Result<Uuid, Box<dyn Error>> {
    let listed = providers.list_web().await?;
    Ok(listed.iter().find(|view| view.kind == kind).ok_or(format!("{kind:?} missing"))?.id)
}

fn kinds(backends: &[WebBackend]) -> Vec<WebProviderKind> {
    backends.iter().map(|backend| backend.kind).collect()
}

fn rank(views: &[WebProviderView], kind: WebProviderKind) -> Option<(i32, i32)> {
    views.iter().find(|view| view.kind == kind).map(|view| (view.search_rank, view.fetch_rank))
}

#[tokio::test]
async fn web_providers_are_seeded_once_and_guard_their_keys() -> TestResult {
    let providers = service(db::in_memory().await?);
    let seeded = providers.list_web().await?;
    let fetch = providers.web_backends(WebFunction::Fetch).await?;

    assert_eq!(providers.list_web().await?, seeded, "idempotent seed");
    let seed: Vec<_> = seeded
        .iter()
        .map(|v| (v.kind, v.name.as_str(), v.enabled, v.api_key.as_str(), v.search_rank, v.fetch_rank))
        .collect();
    let expected = [
        (WebProviderKind::Native, "Native", true, "", 0, 0),
        (WebProviderKind::Exa, "Exa", false, "", 1, 1),
        (WebProviderKind::DeepSeek, "DeepSeek", false, "", 2, 2),
    ];
    assert_eq!(seed, expected, "seeded providers");
    assert!(providers.web_backends(WebFunction::Search).await?.is_empty(), "native does not search");
    let native_fetch = WebBackend { kind: WebProviderKind::Native, base_url: String::new(), api_key: String::new() };
    assert_eq!(fetch, [native_fetch], "only native fetches");

    let (native, exa) = (seeded[0].id, seeded[1].id);
    assert_eq!(
        providers.update_web(exa, patch(None, None)).await?,
        seeded[1],
        "an empty patch returns the stored provider"
    );
    let updates = [
        (exa, patch(None, Some(true)), Err("provider key required")),
        (native, patch(None, Some(false)), Ok((false, ""))),
        (native, patch(None, Some(true)), Ok((true, ""))),
        (exa, patch(Some("sk-exa"), Some(true)), Ok((true, "sk-exa"))),
        (exa, patch(Some(""), Some(true)), Ok((false, ""))),
        (exa, patch(Some("sk-next"), None), Ok((false, "sk-next"))),
        (exa, patch(None, Some(true)), Ok((true, "sk-next"))),
        (Uuid::new_v4(), patch(None, None), Err("provider not found")),
    ];
    for (id, input, expected) in updates {
        let label = format!("{input:?}");
        let updated = providers.update_web(id, input).await;
        let updated = updated.as_ref().map(|view| (view.enabled, view.api_key.as_str())).map_err(ToString::to_string);
        assert_eq!(updated, expected.map_err(str::to_owned), "{label}");
    }

    providers.update_web(exa, patch(None, Some(false))).await?;
    let racing = tokio::join!(
        providers.update_web(exa, patch(None, Some(true))),
        providers.update_web(exa, patch(Some(""), None))
    );
    let listed = providers.list_web().await?;
    let after = listed.iter().find(|view| view.id == exa).ok_or("exa vanished")?;
    assert!(!after.enabled || !after.api_key.is_empty(), "never enabled without a key: {after:?} after {racing:?}");
    Ok(())
}

#[tokio::test]
async fn web_orders_validate_exact_sets_and_resolve_backends() -> TestResult {
    let providers = service(db::in_memory().await?);
    let (native, exa, deepseek) = (
        web_id(&providers, WebProviderKind::Native).await?,
        web_id(&providers, WebProviderKind::Exa).await?,
        web_id(&providers, WebProviderKind::DeepSeek).await?,
    );
    providers.update_web(exa, patch(Some("sk-exa"), Some(true))).await?;
    providers.update_web(deepseek, patch(Some("sk-deepseek"), Some(true))).await?;
    let initial_search = providers.web_backends(WebFunction::Search).await?;
    let initial_fetch = providers.web_backends(WebFunction::Fetch).await?;

    let search_order = providers.set_web_order(WebFunction::Search, &[deepseek, exa]).await?;
    let fetch_order = providers.set_web_order(WebFunction::Fetch, &[deepseek, exa, native]).await?;
    let search = providers.web_backends(WebFunction::Search).await?;
    let fetch = providers.web_backends(WebFunction::Fetch).await?;

    assert_eq!(kinds(&initial_search), [WebProviderKind::Exa, WebProviderKind::DeepSeek], "initial search order");
    let all = [WebProviderKind::Native, WebProviderKind::Exa, WebProviderKind::DeepSeek];
    assert_eq!(kinds(&initial_fetch), all, "initial fetch order");
    assert_eq!(rank(&search_order, WebProviderKind::DeepSeek).map(|r| r.0), Some(0), "deepseek searches first");
    assert_eq!(rank(&search_order, WebProviderKind::Exa).map(|r| r.0), Some(1), "exa searches second");
    let fetch_ranks: Vec<_> = all.iter().map(|&kind| rank(&fetch_order, kind).map(|r| r.1)).collect();
    assert_eq!(fetch_ranks, [Some(2), Some(1), Some(0)], "fetch ranks");
    let search_backends = [
        WebBackend {
            kind: WebProviderKind::DeepSeek,
            base_url: "https://api.deepseek.com".to_owned(),
            api_key: "sk-deepseek".to_owned(),
        },
        WebBackend {
            kind: WebProviderKind::Exa,
            base_url: "https://api.exa.ai".to_owned(),
            api_key: "sk-exa".to_owned(),
        },
    ];
    assert_eq!(search, search_backends, "updated search backends");
    assert_eq!(
        kinds(&fetch),
        [WebProviderKind::DeepSeek, WebProviderKind::Exa, WebProviderKind::Native],
        "updated fetch order"
    );

    for (function, ids) in [
        (WebFunction::Search, Vec::new()),
        (WebFunction::Search, vec![exa, exa]),
        (WebFunction::Search, vec![exa, deepseek, native]),
        (WebFunction::Fetch, vec![exa, deepseek]),
        (WebFunction::Fetch, vec![exa, deepseek, Uuid::new_v4()]),
    ] {
        let ordered = providers.set_web_order(function, &ids).await;
        assert!(matches!(ordered, Err(ProviderError::NotFound)), "invalid order {function:?} {ids:?}: {ordered:?}");
    }
    let unchanged = providers.list_web().await?;
    assert_eq!(rank(&unchanged, WebProviderKind::DeepSeek), Some((0, 0)), "ranks kept after invalid orders");

    providers.update_web(exa, patch(None, Some(false))).await?;
    providers.update_web(deepseek, patch(Some(""), None)).await?;
    providers.update_web(native, patch(None, Some(false))).await?;
    assert!(providers.web_backends(WebFunction::Search).await?.is_empty(), "no enabled search backends");
    assert!(providers.web_backends(WebFunction::Fetch).await?.is_empty(), "no enabled fetch backends");
    Ok(())
}

#[tokio::test]
async fn web_failures_are_crypto_or_store_errors() -> TestResult {
    let db = db::in_memory().await?;
    let providers = service(db.clone());
    let exa = web_id(&providers, WebProviderKind::Exa).await?;
    providers.update_web(exa, patch(Some("sk-exa"), Some(true))).await?;
    let rotated = ProviderService::new(db.clone(), "rotated", NoConnector);
    let mut failures = vec![
        ("search with a rotated secret", rotated.web_backends(WebFunction::Search).await.err()),
        ("list with a rotated secret", rotated.list_web().await.err()),
    ];
    sqlx::query("UPDATE web_providers SET api_key = 'not sealed' WHERE kind = 'exa'").execute(&db).await?;
    failures.push(("list a corrupt key", providers.list_web().await.err()));
    for (operation, failure) in failures {
        assert!(matches!(failure, Some(ProviderError::Crypto(_))), "{operation}: {failure:?}");
    }

    sqlx::query("UPDATE web_providers SET kind = 'bogus' WHERE id = ?").bind(exa).execute(&db).await?;
    let mut failures = vec![("unknown kind", providers.update_web(exa, UpdateWebInput::default()).await.err())];
    db.close().await;
    failures.extend([
        ("list", providers.list_web().await.err()),
        ("update", providers.update_web(exa, UpdateWebInput::default()).await.err()),
        ("order", providers.set_web_order(WebFunction::Search, &[]).await.err()),
        ("search backends", providers.web_backends(WebFunction::Search).await.err()),
        ("fetch backends", providers.web_backends(WebFunction::Fetch).await.err()),
    ]);
    for (operation, failure) in failures {
        assert!(failure.as_ref().is_some_and(|e| e.to_string().starts_with("store:")), "{operation}: {failure:?}");
    }
    Ok(())
}
