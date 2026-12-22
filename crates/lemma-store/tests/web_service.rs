//! Web provider storage, ordering, and backend resolution flows.

use std::env;
use std::error::Error;
use std::fs;
use std::io;
use std::path::PathBuf;

use futures::future;
use serde_json::{Value, json};
use uuid::Uuid;

use lemma_core::{
    Adapter, BoxEventStream, Connector, ContextWindowRegistry, Endpoint, Failure, FailureReason,
    ModelError, ModelRequest,
};
use lemma_store::crypto::CryptoError;
use lemma_store::provider::{
    ProviderError, ProviderService, UpdateWebInput, WebFunction, WebProviderKind, WebProviderView,
    WebSearchKind,
};

#[derive(Debug)]
struct NoAdapter;

impl Adapter for NoAdapter {
    async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        Err(ModelError::new(Failure::new(
            FailureReason::Internal,
            "no model".to_owned(),
        )))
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

    async fn fetch_context_windows(&self) -> Result<ContextWindowRegistry, ModelError> {
        Err(ModelError::new(Failure::new(
            FailureReason::ProviderUnreachable,
            "models.dev unreachable".to_owned(),
        )))
    }
}

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> io::Result<Self> {
        let dir = env::temp_dir().join(format!("lemma-web-{}", Uuid::new_v4()));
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

fn service(dir: &TempDir) -> Result<ProviderService<NoConnector>, ProviderError> {
    ProviderService::open(&dir.0, "test-secret-key", NoConnector)
}

async fn seeded_service(dir: &TempDir) -> Result<ProviderService<NoConnector>, ProviderError> {
    let svc = service(dir)?;
    svc.seed_defaults().await?;
    Ok(svc)
}

fn view(
    views: &[WebProviderView],
    kind: WebProviderKind,
) -> Result<&WebProviderView, Box<dyn Error>> {
    views
        .iter()
        .find(|view| view.kind == kind)
        .ok_or_else(|| format!("{kind:?} missing").into())
}

async fn enable(
    providers: &ProviderService<NoConnector>,
    kind: WebProviderKind,
    key: &str,
) -> Result<WebProviderView, Box<dyn Error>> {
    let id = view(&providers.list_web().await?, kind)?.id;
    Ok(providers
        .update_web(
            id,
            UpdateWebInput {
                api_key: Some(key.to_owned()),
                enabled: Some(true),
            },
        )
        .await?)
}

#[tokio::test]
async fn web_providers_are_seeded_once() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    assert!(
        providers.list_web().await?.is_empty(),
        "list_web does not seed on read path"
    );
    assert!(
        providers.web_search_backends().await?.is_empty(),
        "web_search_backends does not seed on read path"
    );
    assert!(
        providers.web_fetch_backends().await?.is_empty(),
        "web_fetch_backends does not seed on read path"
    );
    providers.seed_defaults().await?;
    let first = providers.list_web().await?;
    providers.seed_defaults().await?;
    let second = providers.list_web().await?;
    let search = providers.web_search_backends().await?;
    let fetch = providers.web_fetch_backends().await?;

    assert_eq!(second, first, "idempotent seed");
    assert_eq!(
        first.iter().map(|view| view.kind).collect::<Vec<_>>(),
        [
            WebProviderKind::Native,
            WebProviderKind::Exa,
            WebProviderKind::DeepSeek,
        ],
        "seeded kinds in order"
    );
    assert!(first[0].enabled, "native fetch starts enabled");
    assert!(
        !first[1].enabled && !first[2].enabled,
        "accounts start disabled"
    );
    assert!(
        first.iter().all(|view| view.api_key.is_empty()),
        "no initial keys"
    );
    assert_eq!(first[0].name, "Native", "native display name");
    assert_eq!(first[1].name, "Exa", "exa display name");
    assert_eq!(first[2].name, "DeepSeek", "deepseek display name");
    for (index, view) in first.iter().enumerate() {
        assert_eq!(view.search_rank, index as i32, "initial search rank");
        assert_eq!(view.fetch_rank, index as i32, "initial fetch rank");
    }
    assert!(search.is_empty(), "native does not search");
    assert_eq!(fetch.len(), 1, "only native fetch is configured");
    assert_eq!(
        fetch[0].kind,
        WebProviderKind::Native,
        "native backend kind"
    );
    assert_eq!(fetch[0].base_url, "", "native backend base URL");
    assert_eq!(fetch[0].api_key, "", "native backend api key");
    Ok(())
}

#[tokio::test]
async fn web_updates_validate_keys_and_clear_atomically() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = seeded_service(&dir).await?;
    let listed = providers.list_web().await?;
    let native = view(&listed, WebProviderKind::Native)?;
    let exa = view(&listed, WebProviderKind::Exa)?;

    let unchanged = providers
        .update_web(exa.id, UpdateWebInput::default())
        .await?;
    let without_key = providers
        .update_web(
            exa.id,
            UpdateWebInput {
                enabled: Some(true),
                ..Default::default()
            },
        )
        .await;
    let disabled_native = providers
        .update_web(
            native.id,
            UpdateWebInput {
                enabled: Some(false),
                ..Default::default()
            },
        )
        .await?;
    let enabled_native = providers
        .update_web(
            native.id,
            UpdateWebInput {
                enabled: Some(true),
                ..Default::default()
            },
        )
        .await?;
    let enabled = providers
        .update_web(
            exa.id,
            UpdateWebInput {
                api_key: Some("sk-exa".to_owned()),
                enabled: Some(true),
            },
        )
        .await?;
    let cleared = providers
        .update_web(
            exa.id,
            UpdateWebInput {
                api_key: Some(String::new()),
                enabled: Some(true),
            },
        )
        .await?;
    let keyed = providers
        .update_web(
            exa.id,
            UpdateWebInput {
                api_key: Some("sk-next".to_owned()),
                enabled: None,
            },
        )
        .await?;
    let reenabled = providers
        .update_web(
            exa.id,
            UpdateWebInput {
                enabled: Some(true),
                api_key: None,
            },
        )
        .await?;
    let missing = providers
        .update_web(Uuid::new_v4(), UpdateWebInput::default())
        .await;

    assert_eq!(&unchanged, exa, "empty patch");
    assert!(
        matches!(without_key, Err(ProviderError::KeyRequired)),
        "enable without key: {without_key:?}"
    );
    assert!(!disabled_native.enabled, "native disabled");
    assert!(
        enabled_native.enabled && enabled_native.api_key.is_empty(),
        "native needs no key"
    );
    assert!(
        enabled.enabled && enabled.api_key == "sk-exa",
        "key enables account"
    );
    assert!(
        !cleared.enabled && cleared.api_key.is_empty(),
        "clear overrides enable"
    );
    assert!(
        !keyed.enabled && keyed.api_key == "sk-next",
        "key patch retains disabled state"
    );
    assert!(
        reenabled.enabled && reenabled.api_key == "sk-next",
        "saved key enables account"
    );
    assert!(
        matches!(missing, Err(ProviderError::NotFound)),
        "missing web provider: {missing:?}"
    );
    Ok(())
}

#[tokio::test]
async fn web_orders_validate_exact_sets_and_resolve_backends() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = seeded_service(&dir).await?;
    let exa = enable(&providers, WebProviderKind::Exa, "sk-exa").await?;
    let deepseek = enable(&providers, WebProviderKind::DeepSeek, "sk-deepseek").await?;
    let listed = providers.list_web().await?;
    let native = view(&listed, WebProviderKind::Native)?;

    let initial_search = providers.web_search_backends().await?;
    let initial_fetch = providers.web_fetch_backends().await?;
    let search_order = providers
        .set_web_order(WebFunction::Search, &[deepseek.id, exa.id])
        .await?;
    let fetch_order = providers
        .set_web_order(WebFunction::Fetch, &[deepseek.id, exa.id, native.id])
        .await?;
    let search = providers.web_search_backends().await?;
    let fetch = providers.web_fetch_backends().await?;

    assert_eq!(
        initial_search
            .iter()
            .map(|backend| backend.kind)
            .collect::<Vec<_>>(),
        [WebSearchKind::Exa, WebSearchKind::DeepSeek],
        "initial search backend order"
    );
    assert_eq!(
        initial_fetch
            .iter()
            .map(|backend| backend.kind)
            .collect::<Vec<_>>(),
        [
            WebProviderKind::Native,
            WebProviderKind::Exa,
            WebProviderKind::DeepSeek,
        ],
        "initial fetch backend order"
    );
    assert_eq!(
        view(&search_order, WebProviderKind::DeepSeek)?.search_rank,
        0,
        "deepseek search rank"
    );
    assert_eq!(
        view(&search_order, WebProviderKind::Exa)?.search_rank,
        1,
        "exa search rank"
    );
    assert_eq!(
        view(&fetch_order, WebProviderKind::DeepSeek)?.fetch_rank,
        0,
        "deepseek fetch rank"
    );
    assert_eq!(
        view(&fetch_order, WebProviderKind::Exa)?.fetch_rank,
        1,
        "exa fetch rank"
    );
    assert_eq!(
        view(&fetch_order, WebProviderKind::Native)?.fetch_rank,
        2,
        "native fetch rank"
    );
    assert_eq!(
        search
            .iter()
            .map(|backend| backend.kind)
            .collect::<Vec<_>>(),
        [WebSearchKind::DeepSeek, WebSearchKind::Exa],
        "updated search backend order"
    );
    assert_eq!(
        search[0].base_url, "https://api.deepseek.com",
        "deepseek base URL"
    );
    assert_eq!(search[0].api_key, "sk-deepseek", "deepseek key");
    assert_eq!(search[1].base_url, "https://api.exa.ai", "exa base URL");
    assert_eq!(search[1].api_key, "sk-exa", "exa key");
    assert_eq!(
        fetch.iter().map(|backend| backend.kind).collect::<Vec<_>>(),
        [
            WebProviderKind::DeepSeek,
            WebProviderKind::Exa,
            WebProviderKind::Native,
        ],
        "updated fetch backend order"
    );

    for (function, ids) in [
        (WebFunction::Search, Vec::new()),
        (WebFunction::Search, vec![exa.id, exa.id]),
        (WebFunction::Search, vec![exa.id, deepseek.id, native.id]),
        (WebFunction::Fetch, vec![exa.id, deepseek.id]),
        (
            WebFunction::Fetch,
            vec![exa.id, deepseek.id, Uuid::new_v4()],
        ),
    ] {
        let result = providers.set_web_order(function, &ids).await;
        assert!(
            matches!(result, Err(ProviderError::NotFound)),
            "invalid order: {result:?}"
        );
    }
    let unchanged = providers.list_web().await?;
    assert_eq!(
        view(&unchanged, WebProviderKind::DeepSeek)?.search_rank,
        0,
        "search rank preserved after invalid update"
    );
    assert_eq!(
        view(&unchanged, WebProviderKind::Native)?.fetch_rank,
        2,
        "fetch rank preserved after invalid update"
    );

    providers
        .update_web(
            exa.id,
            UpdateWebInput {
                enabled: Some(false),
                ..Default::default()
            },
        )
        .await?;
    providers
        .update_web(
            deepseek.id,
            UpdateWebInput {
                api_key: Some(String::new()),
                ..Default::default()
            },
        )
        .await?;
    providers
        .update_web(
            native.id,
            UpdateWebInput {
                enabled: Some(false),
                ..Default::default()
            },
        )
        .await?;
    assert!(
        providers.web_search_backends().await?.is_empty(),
        "no enabled search backends"
    );
    assert!(
        providers.web_fetch_backends().await?.is_empty(),
        "no enabled fetch backends"
    );
    Ok(())
}

#[tokio::test]
async fn web_key_races_and_open_failures_never_return_invalid_backends()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = seeded_service(&dir).await?;
    let exa = enable(&providers, WebProviderKind::Exa, "sk-exa").await?;
    providers
        .update_web(
            exa.id,
            UpdateWebInput {
                enabled: Some(false),
                ..Default::default()
            },
        )
        .await?;

    let enabling = providers.update_web(
        exa.id,
        UpdateWebInput {
            enabled: Some(true),
            ..Default::default()
        },
    );
    let clear = providers.update_web(
        exa.id,
        UpdateWebInput {
            api_key: Some(String::new()),
            ..Default::default()
        },
    );
    let (enabled, cleared) = tokio::join!(enabling, clear);
    let listed = providers.list_web().await?;
    let after = view(&listed, WebProviderKind::Exa)?;
    assert!(
        !after.enabled || !after.api_key.is_empty(),
        "enabled={} api_key={} enable={enabled:?} clear={cleared:?}",
        after.enabled,
        after.api_key
    );

    enable(&providers, WebProviderKind::Exa, "sk-exa").await?;
    let rotated = ProviderService::open(&dir.0, "rotated", NoConnector)?;
    let opened = rotated.web_search_backends().await;
    let listed_rotated = rotated.list_web().await;
    let mut file: Value = serde_json::from_slice(&fs::read(dir.file())?)?;
    let stored = file["web_providers"]
        .as_array_mut()
        .and_then(|stored| stored.iter_mut().find(|web| web["kind"] == "exa"))
        .ok_or("stored exa")?;
    stored["api_key"] = json!("not sealed");
    fs::write(dir.file(), file.to_string())?;
    let listed_corrupted = service(&dir)?.list_web().await;
    assert!(
        matches!(
            opened,
            Err(ProviderError::KeyUnreadable(CryptoError::Decrypt))
        ),
        "key open failure: {opened:?}"
    );
    assert!(
        matches!(
            listed_rotated,
            Err(ProviderError::KeyUnreadable(CryptoError::Decrypt))
        ),
        "list_web with rotated secret: {listed_rotated:?}"
    );
    assert!(
        matches!(
            listed_corrupted,
            Err(ProviderError::KeyUnreadable(CryptoError::Encoding))
        ),
        "list_web with corrupted ciphertext: {listed_corrupted:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_failed_web_write_changes_nothing_and_the_call_succeeds_once_writable()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = seeded_service(&dir).await?;
    let before = providers.list_web().await?;
    let exa = view(&before, WebProviderKind::Exa)?.id;
    let deepseek = view(&before, WebProviderKind::DeepSeek)?.id;
    let keyed = || UpdateWebInput {
        api_key: Some("sk-exa".to_owned()),
        enabled: Some(true),
    };

    fs::create_dir(dir.staged())?;
    let updated = providers.update_web(exa, keyed()).await;
    let ordered = providers
        .set_web_order(WebFunction::Search, &[deepseek, exa])
        .await;

    assert!(
        matches!(updated, Err(ProviderError::Store(_))),
        "update: {updated:?}"
    );
    assert!(
        matches!(ordered, Err(ProviderError::Store(_))),
        "order: {ordered:?}"
    );
    assert_eq!(providers.list_web().await?, before, "memory unchanged");

    fs::remove_dir(dir.staged())?;
    providers.update_web(exa, keyed()).await?;
    providers
        .set_web_order(WebFunction::Search, &[deepseek, exa])
        .await?;
    Ok(())
}

#[tokio::test]
async fn concurrent_web_updates_are_all_kept() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = seeded_service(&dir).await?;
    let before = providers.list_web().await?;
    let native = view(&before, WebProviderKind::Native)?.id;
    let exa = view(&before, WebProviderKind::Exa)?.id;
    let deepseek = view(&before, WebProviderKind::DeepSeek)?.id;

    let updated = future::join_all(
        [(exa, "sk-exa"), (deepseek, "sk-deepseek"), (native, "")].map(|(id, key)| {
            providers.update_web(
                id,
                UpdateWebInput {
                    api_key: Some(key.to_owned()),
                    enabled: None,
                },
            )
        }),
    );
    let order = [deepseek, exa, native];
    let ordered = providers.set_web_order(WebFunction::Fetch, &order);
    let (updated, ordered) = tokio::join!(updated, ordered);
    for result in updated {
        result?;
    }
    ordered?;

    let listed = providers.list_web().await?;
    let native = view(&listed, WebProviderKind::Native)?;
    let exa = view(&listed, WebProviderKind::Exa)?;
    let deepseek = view(&listed, WebProviderKind::DeepSeek)?;
    assert_eq!(
        (
            native.enabled,
            exa.api_key.as_str(),
            deepseek.api_key.as_str()
        ),
        (false, "sk-exa", "sk-deepseek")
    );
    assert_eq!(
        (deepseek.fetch_rank, exa.fetch_rank, native.fetch_rank),
        (0, 1, 2)
    );
    assert_eq!(
        service(&dir)?.list_web().await?,
        listed,
        "the file holds them"
    );
    Ok(())
}

#[tokio::test]
async fn an_unknown_stored_kind_fails_open_as_store_error() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let file = json!({
        "providers": [],
        "web_providers": [{
            "id": Uuid::new_v4(),
            "kind": "bogus",
            "api_key": "",
            "enabled": false,
            "search_rank": 0,
            "fetch_rank": 0,
        }],
    });
    fs::write(dir.file(), file.to_string())?;

    let opened = service(&dir);

    assert!(
        matches!(opened, Err(ProviderError::Store(_))),
        "unknown kind: {opened:?}"
    );
    Ok(())
}
