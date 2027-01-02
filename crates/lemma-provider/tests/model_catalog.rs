//! Where new models get their metadata from: the bundled snapshot, the cache in the data
//! directory, and the background refresh from models.dev.

mod common;

use std::collections::BTreeMap;
use std::error::Error;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{env, fs, io};

use lemma_ai::LlmClient;
use lemma_core::ApiFormat;
use lemma_provider::{
    CatalogFile, ModelRegistry, ProviderError, ProviderService, RegistryModel, RegistryProvider,
};
use serde_json::{Value, json};
use tokio::time;
use uuid::Uuid;

use crate::common::{FakeNetwork, cache_path, seed_catalog, write_cache};

const REFRESH_INTERVAL: Duration = Duration::from_secs(2 * 60 * 60);
const COOLDOWN: Duration = Duration::from_secs(10 * 60);
/// On the paused clock this ends only after every task and blocking call has settled.
const SETTLED: Duration = Duration::from_secs(1);
const MODEL: &str = "catalog-test-model";

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> io::Result<Self> {
        let dir = env::temp_dir().join(format!("lemma-catalog-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn cached(&self) -> Result<CatalogFile, Box<dyn Error>> {
        Ok(CatalogFile::from_json(&fs::read(cache_path(&self.0))?)?)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn service(dir: &TempDir, network: &FakeNetwork) -> Result<ProviderService, ProviderError> {
    let client = LlmClient::new(network.transport());
    ProviderService::open(&dir.0, client, network.transport())
}

/// A registry that lists only [`MODEL`], with `window`.
fn registry(window: u32) -> ModelRegistry {
    let model = RegistryModel {
        context_window: Some(window),
        ..RegistryModel::default()
    };
    ModelRegistry {
        providers: vec![RegistryProvider {
            api_urls: vec!["https://api.example.com".to_owned()],
            models: BTreeMap::from([(MODEL.to_owned(), model)]),
        }],
    }
}

fn catalog(window: u32, fetched_at: SystemTime, etag: &str) -> CatalogFile {
    CatalogFile::new(
        Arc::new(registry(window)),
        fetched_at,
        Some(etag.to_owned()),
    )
}

async fn window_of(providers: &ProviderService, id: &str) -> Option<u32> {
    let ids = [id.to_owned()];
    let built = providers
        .new_models(ApiFormat::OpenAiChatCompletions, "", &ids)
        .await;
    built[0].context_window
}

fn bundled() -> Result<CatalogFile, Box<dyn Error>> {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/models-dev/snapshot.json");
    Ok(CatalogFile::from_json(&fs::read(path)?)?)
}

/// A model of the bundled snapshot with the window it publishes.
fn bundled_model() -> Result<(String, u32), Box<dyn Error>> {
    let bundled = bundled()?;
    let models = bundled.registry.providers.iter().flat_map(|p| &p.models);
    for (id, _) in models {
        if let Some(window) = bundled.registry.find("", id).and_then(|m| m.context_window) {
            return Ok((id.clone(), window));
        }
    }
    Err("the snapshot publishes no window".into())
}

fn entity_tags(network: &FakeNetwork) -> Vec<Option<String>> {
    let sent = network.sent().into_iter();
    sent.map(|sent| {
        let mut headers = sent.headers.into_iter();
        headers.find_map(|(name, value)| (name == "If-None-Match").then_some(value))
    })
    .collect()
}

#[tokio::test]
async fn reads_use_the_bundled_snapshot_without_a_request() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let network = FakeNetwork::publishing(&registry(1), "W/\"new\"");
    let providers = service(&dir, &network)?;
    let (id, window) = bundled_model()?;

    assert_eq!(window_of(&providers, &id).await, Some(window), "{id}");
    assert_eq!(window_of(&providers, MODEL).await, None);
    assert_eq!(network.sent(), [], "reading triggers no refresh");
    assert!(!dir.0.join("cache").exists(), "reading writes no cache");
    Ok(())
}

#[tokio::test]
async fn an_unusable_cache_falls_back_to_the_bundled_snapshot_and_is_kept()
-> Result<(), Box<dyn Error>> {
    let (id, window) = bundled_model()?;
    let valid = serde_json::to_value(catalog(7, SystemTime::now(), "W/\"a\""))?;
    let with = |field: &str, value: Value| {
        let mut file = valid.clone();
        file[field] = value;
        file.to_string()
    };
    for content in [
        "not json".to_owned(),
        with("schema_version", json!(0)),
        with("source_url", json!("https://example.com/api.json")),
        with("registry", json!({ "providers": [] })),
        with("fetched_at", json!(u64::MAX)),
        with("etag", json!("W/\"a\"\r\n")),
        with("etag", json!("W/\"\u{e9}\"")),
        with("etag", json!("")),
    ] {
        let dir = TempDir::new()?;
        write_cache(&dir.0, content.as_bytes())?;
        let providers = service(&dir, &FakeNetwork::offline())?;

        assert_eq!(window_of(&providers, &id).await, Some(window), "{content}");
        assert_eq!(window_of(&providers, MODEL).await, None, "{content}");
        assert_eq!(fs::read_to_string(cache_path(&dir.0))?, content);
    }

    let dir = TempDir::new()?;
    fs::create_dir_all(cache_path(&dir.0))?;
    let providers = service(&dir, &FakeNetwork::offline())?;
    assert_eq!(
        window_of(&providers, &id).await,
        Some(window),
        "a cache that cannot be read"
    );
    Ok(())
}

#[tokio::test]
async fn the_newer_of_cache_and_bundled_snapshot_is_used() -> Result<(), Box<dyn Error>> {
    let (id, _) = bundled_model()?;
    let bundled_at = bundled()?.fetched_at;
    let second = Duration::from_secs(1);

    for (fetched_at, cached_window, serves_bundled) in [
        (bundled_at - second, None, true),
        (bundled_at + second, Some(7), false),
    ] {
        let dir = TempDir::new()?;
        let file = catalog(7, fetched_at, "W/\"a\"");
        write_cache(&dir.0, &serde_json::to_vec(&file)?)?;
        let providers = service(&dir, &FakeNetwork::offline())?;

        assert_eq!(window_of(&providers, MODEL).await, cached_window);
        assert_eq!(
            window_of(&providers, &id).await.is_some(),
            serves_bundled,
            "{id}"
        );
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_changed_registry_replaces_the_bundled_one_and_survives_a_restart()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let network = FakeNetwork::publishing(&registry(7), "W/\"new\"");
    let providers = service(&dir, &network)?;

    providers.start_catalog_refresh().await;
    providers.start_catalog_refresh().await;
    time::sleep(SETTLED).await;

    assert_eq!(window_of(&providers, MODEL).await, Some(7));
    assert_eq!(entity_tags(&network), [bundled()?.etag], "one request");
    providers.close().await;
    assert_eq!(dir.cached()?.etag.as_deref(), Some("W/\"new\""));
    let restarted = service(&dir, &FakeNetwork::offline())?;
    assert_eq!(window_of(&restarted, MODEL).await, Some(7));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn an_unchanged_bundled_registry_is_not_cached() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let etag = bundled()?.etag.ok_or("the snapshot has no entity tag")?;
    let network = FakeNetwork::publishing(&registry(8), &etag);
    let providers = service(&dir, &network)?;

    providers.start_catalog_refresh().await;
    time::sleep(SETTLED).await;

    assert_eq!(entity_tags(&network), [Some(etag)]);
    let (id, window) = bundled_model()?;
    assert_eq!(window_of(&providers, &id).await, Some(window), "{id}");
    providers.close().await;
    assert!(!dir.0.join("cache").exists(), "nothing is written");
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn an_unchanged_cached_registry_keeps_its_file_and_its_download_time()
-> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let file = catalog(7, bundled()?.fetched_at, "W/\"same\"");
    let before = serde_json::to_vec_pretty(&file)?;
    write_cache(&dir.0, &before)?;
    let network = FakeNetwork::publishing(&registry(8), "W/\"same\"");
    let providers = service(&dir, &network)?;

    providers.start_catalog_refresh().await;
    time::sleep(SETTLED).await;

    assert_eq!(window_of(&providers, MODEL).await, Some(7));
    assert_eq!(fs::read(cache_path(&dir.0))?, before);

    time::sleep(REFRESH_INTERVAL).await;
    assert_eq!(
        entity_tags(&network),
        [file.etag.clone(), file.etag],
        "refreshed again after two hours"
    );
    providers.close().await;

    let mut aged = dir.cached()?;
    aged.fetched_at -= Duration::from_secs(1);
    write_cache(&dir.0, &serde_json::to_vec(&aged)?)?;
    let upgraded = service(&dir, &FakeNetwork::offline())?;
    assert_eq!(
        window_of(&upgraded, MODEL).await,
        None,
        "a snapshot bundled one second after the download takes precedence"
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_failed_refresh_keeps_the_catalog_and_is_retried_every_ten_minutes()
-> Result<(), Box<dyn Error>> {
    for network in [
        FakeNetwork::offline(),
        FakeNetwork::refusing(503, "down"),
        FakeNetwork::serving("<html>"),
    ] {
        let dir = TempDir::new()?;
        seed_catalog(&dir.0, &registry(7))?;
        let before = fs::read(cache_path(&dir.0))?;
        let providers = service(&dir, &network)?;

        providers.start_catalog_refresh().await;
        time::sleep(COOLDOWN - SETTLED).await;
        assert_eq!(network.sent().len(), 1, "{network:?}");
        time::sleep(SETTLED * 2).await;
        assert_eq!(network.sent().len(), 2, "{network:?}");
        time::sleep(COOLDOWN).await;

        assert_eq!(network.sent().len(), 3, "no backoff: {network:?}");
        assert_eq!(window_of(&providers, MODEL).await, Some(7));
        assert_eq!(fs::read(cache_path(&dir.0))?, before, "the cache is kept");
        providers.close().await;
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_refreshed_registry_is_used_even_when_it_cannot_be_cached() -> Result<(), Box<dyn Error>>
{
    let dir = TempDir::new()?;
    fs::write(dir.0.join("cache"), "a file where the directory belongs")?;
    let network = FakeNetwork::publishing(&registry(7), "W/\"new\"");
    let providers = service(&dir, &network)?;

    providers.start_catalog_refresh().await;
    time::sleep(SETTLED).await;

    assert_eq!(window_of(&providers, MODEL).await, Some(7));
    providers.close().await;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn closing_cancels_a_refresh_in_flight_and_prevents_later_ones() -> Result<(), Box<dyn Error>>
{
    let dir = TempDir::new()?;
    let network = FakeNetwork::silent();
    let providers = service(&dir, &network)?;
    providers.start_catalog_refresh().await;
    time::sleep(SETTLED).await;
    assert_eq!(network.sent().len(), 1, "the refresh waits for an answer");

    time::timeout(SETTLED, providers.close()).await?;
    providers.close().await;
    providers.start_catalog_refresh().await;
    time::sleep(REFRESH_INTERVAL * 2).await;

    assert_eq!(network.sent().len(), 1, "no refresh after closing");
    assert!(!dir.0.join("cache").exists(), "nothing is written");
    let (id, window) = bundled_model()?;
    assert_eq!(window_of(&providers, &id).await, Some(window));
    Ok(())
}

#[test]
fn a_catalog_file_stores_its_fetch_time_in_unix_seconds() -> Result<(), Box<dyn Error>> {
    let fetched_at = UNIX_EPOCH + Duration::from_secs(1_798_755_600);

    let stored = serde_json::to_value(catalog(7, fetched_at, "W/\"a\""))?;

    assert_eq!(
        stored,
        json!({
            "schema_version": 1,
            "source_url": "https://models.dev/experimental/v2.0/api.json",
            "fetched_at": 1_798_755_600,
            "etag": "W/\"a\"",
            "registry": { "providers": [{
                "api_urls": ["https://api.example.com"],
                "models": { MODEL: { "context_window": 7 } },
            }] },
        })
    );
    Ok(())
}
