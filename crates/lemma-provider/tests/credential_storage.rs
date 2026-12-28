//! API keys in `auth.db` beside `providers.json` in a temporary data directory.

mod common;

use std::collections::BTreeMap;
use std::error::Error;
use std::path::PathBuf;
use std::{env, fs, io};

use futures::future;
use lemma_ai::LlmClient;
use lemma_core::ApiFormat;
use lemma_provider::{
    CreateProviderInput, ProviderError, ProviderService, ProviderView, UpdateProviderInput,
    UpdateWebInput, WebFunction, WebProviderKind, WebProviderView,
};
use rusqlite::Connection;
use uuid::Uuid;

use crate::common::FakeNetwork;

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> io::Result<Self> {
        let dir = env::temp_dir().join(format!("lemma-credentials-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }

    fn settings(&self) -> PathBuf {
        self.0.join("providers.json")
    }

    /// Occupying this path with a directory makes every write of `providers.json` fail.
    fn staged(&self) -> PathBuf {
        self.0.join("providers.json.tmp")
    }

    fn auth(&self) -> PathBuf {
        self.0.join("auth.db")
    }

    /// The rows of `auth.db`.
    fn keys(&self) -> rusqlite::Result<BTreeMap<String, String>> {
        Connection::open(self.auth())?
            .prepare("SELECT id, secret FROM credentials")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

type State = (Vec<ProviderView>, Vec<WebProviderView>);

fn service(dir: &TempDir) -> Result<ProviderService, ProviderError> {
    let transport = FakeNetwork::offline().transport();
    ProviderService::open(&dir.0, LlmClient::new(transport.clone()), transport)
}

async fn state(providers: &ProviderService) -> State {
    (providers.list().await, providers.list_web().await)
}

fn new_provider(identifier: &str, api_key: &str) -> CreateProviderInput {
    CreateProviderInput {
        api_format: ApiFormat::OpenAiChatCompletions,
        identifier: identifier.to_owned(),
        name: String::new(),
        base_url: "https://api.example.com".to_owned(),
        api_key: api_key.to_owned(),
        api_path: String::new(),
        models_path: String::new(),
        models: Vec::new(),
    }
}

fn key(api_key: &str) -> UpdateProviderInput {
    UpdateProviderInput {
        api_key: Some(api_key.to_owned()),
        ..Default::default()
    }
}

fn web_key(api_key: &str) -> UpdateWebInput {
    UpdateWebInput {
        api_key: Some(api_key.to_owned()),
        enabled: None,
    }
}

async fn web_id(
    providers: &ProviderService,
    kind: WebProviderKind,
) -> Result<Uuid, Box<dyn Error>> {
    let listed = providers.list_web().await;
    let web = listed.iter().find(|web| web.kind == kind);
    Ok(web.ok_or("web provider missing")?.id)
}

fn rows<const N: usize>(rows: [(String, &str); N]) -> BTreeMap<String, String> {
    rows.map(|(id, secret)| (id, secret.to_owned())).into()
}

fn assert_store_error<T>(call: &str, result: Result<T, ProviderError>, named: &str) {
    let Err(ProviderError::Store(message)) = result else {
        panic!("{call} did not fail as a store error");
    };
    assert!(message.contains(named), "{call} names {named}: {message}");
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[tokio::test]
async fn auth_db_appears_with_the_first_key() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.seed_defaults().await?;
    let keyless = providers.create(new_provider("keyless", "")).await?;
    let native = web_id(&providers, WebProviderKind::Native).await?;
    let native = providers.update_web(native, web_key("sk-native")).await?;
    providers.update(keyless.id, key("")).await?;
    assert_eq!(native.api_key, "", "native fetch has no key");
    assert!(!dir.auth().exists(), "no key is set");

    providers.update(keyless.id, key("sk-first")).await?;

    let stored = rows([(format!("provider:{}", keyless.id), "sk-first")]);
    assert_eq!(dir.keys()?, stored, "the only key");
    let names: Vec<_> = fs::read_dir(&dir.0)?
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<Result<_, _>>()?;
    assert_eq!(names.len(), 2, "no sidecar files: {names:?}");
    Ok(())
}

#[cfg(unix)]
#[tokio::test]
async fn only_the_owner_can_access_auth_db() -> Result<(), Box<dyn Error>> {
    use std::fs::Permissions;
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new()?;
    let mode = || fs::metadata(dir.auth()).map(|file| file.permissions().mode() & 0o777);
    service(&dir)?.create(new_provider("main", "sk")).await?;
    assert_eq!(mode()?, 0o600, "a new file");

    fs::set_permissions(dir.auth(), Permissions::from_mode(0o644))?;
    service(&dir)?;

    assert_eq!(mode()?, 0o600, "an existing file");
    Ok(())
}

#[tokio::test]
async fn clearing_a_key_or_deleting_its_provider_removes_the_row() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.seed_defaults().await?;
    let cleared = providers.create(new_provider("cleared", "sk-1")).await?.id;
    let deleted = providers.create(new_provider("deleted", "sk-2")).await?.id;
    let kept = providers.create(new_provider("kept", "sk-3")).await?.id;
    let exa = web_id(&providers, WebProviderKind::Exa).await?;
    providers.update_web(exa, web_key("sk-exa")).await?;
    let all = rows([
        (format!("provider:{cleared}"), "sk-1"),
        (format!("provider:{deleted}"), "sk-2"),
        (format!("provider:{kept}"), "sk-3"),
        ("web:exa".to_owned(), "sk-exa"),
    ]);
    assert_eq!(dir.keys()?, all, "every key has a row");

    providers.update(cleared, key("")).await?;
    providers.delete(deleted).await?;
    providers.update_web(exa, web_key("")).await?;

    let left = rows([(format!("provider:{kept}"), "sk-3")]);
    assert_eq!(dir.keys()?, left, "only the kept key has a row");
    assert_eq!(
        state(&service(&dir)?).await,
        state(&providers).await,
        "the files hold the state in memory"
    );
    Ok(())
}

#[tokio::test]
async fn cleared_deleted_and_replaced_keys_are_zeroed_in_auth_db() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.seed_defaults().await?;
    let cleared_secret = "sk-cleared-zero-check-0123456789abcdef";
    let deleted_secret = "sk-deleted-zero-check-0123456789abcdef";
    let replaced_secret = "sk-replaced-zero-check-0123456789abcdef";
    let web_secret = "sk-web-zero-check-0123456789abcdef";
    let replacement_secret = "sk-replacement-check-0123456789abcdef";

    let cleared = providers
        .create(new_provider("cleared", cleared_secret))
        .await?
        .id;
    let deleted = providers
        .create(new_provider("deleted", deleted_secret))
        .await?
        .id;
    let replaced = providers
        .create(new_provider("replaced", replaced_secret))
        .await?
        .id;
    let exa = web_id(&providers, WebProviderKind::Exa).await?;
    providers.update_web(exa, web_key(web_secret)).await?;

    let before = fs::read(dir.auth())?;
    for (label, secret) in [
        ("cleared", cleared_secret),
        ("deleted", deleted_secret),
        ("replaced", replaced_secret),
        ("web", web_secret),
    ] {
        assert!(
            contains_bytes(&before, secret.as_bytes()),
            "{label} secret is present on disk before removal"
        );
    }

    providers.update(cleared, key("")).await?;
    providers.delete(deleted).await?;
    providers.update(replaced, key(replacement_secret)).await?;
    providers.update_web(exa, web_key("")).await?;

    let after = fs::read(dir.auth())?;
    for (label, secret) in [
        ("cleared", cleared_secret),
        ("deleted", deleted_secret),
        ("replaced", replaced_secret),
        ("web", web_secret),
    ] {
        assert!(
            !contains_bytes(&after, secret.as_bytes()),
            "{label} secret is zeroed in auth.db after removal"
        );
    }
    assert!(
        contains_bytes(&after, replacement_secret.as_bytes()),
        "replacement secret remains stored in auth.db"
    );
    Ok(())
}

#[tokio::test]
async fn an_unchanged_key_leaves_auth_db_alone() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let id = providers.create(new_provider("main", "sk")).await?.id;
    fs::remove_file(dir.auth())?;

    providers.update(id, key("sk")).await?;

    assert!(!dir.auth().exists(), "the same key is not written again");
    Ok(())
}

#[tokio::test]
async fn an_unreadable_auth_db_fails_open_and_is_kept() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let path = dir.auth().display().to_string();

    fs::write(dir.auth(), "not a database")?;
    assert_store_error("open over garbage", service(&dir), &path);
    assert_eq!(
        fs::read_to_string(dir.auth())?,
        "not a database",
        "the content is kept"
    );

    fs::remove_file(dir.auth())?;
    Connection::open(dir.auth())?.execute_batch("CREATE TABLE credentials (other TEXT)")?;
    let foreign = fs::read(dir.auth())?;
    assert_store_error("open over another schema", service(&dir), &path);
    assert_eq!(fs::read(dir.auth())?, foreign, "the content is kept");

    fs::remove_file(dir.auth())?;
    fs::create_dir(dir.auth())?;
    assert_store_error("open over a directory", service(&dir), &path);
    assert!(dir.auth().is_dir(), "the directory is kept");
    Ok(())
}

#[tokio::test]
async fn an_unwritable_auth_db_changes_nothing() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.seed_defaults().await?;
    let id = providers.create(new_provider("main", "")).await?.id;
    let exa = web_id(&providers, WebProviderKind::Exa).await?;
    let before = state(&providers).await;
    let settings = fs::read(dir.settings())?;

    fs::create_dir(dir.auth())?;
    let created = providers.create(new_provider("backup", "sk")).await;
    let updated = providers.update(id, key("sk")).await;
    let updated_web = providers.update_web(exa, web_key("sk")).await;

    let path = dir.auth().display().to_string();
    assert_store_error("create", created, &path);
    assert_store_error("update", updated, &path);
    assert_store_error("update_web", updated_web, &path);
    assert_eq!(state(&providers).await, before, "memory is unchanged");
    assert_eq!(fs::read(dir.settings())?, settings, "the file is unchanged");
    Ok(())
}

#[tokio::test]
async fn a_failed_providers_json_write_rolls_the_key_back() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.seed_defaults().await?;
    let id = providers.create(new_provider("main", "sk-1")).await?.id;
    let exa = web_id(&providers, WebProviderKind::Exa).await?;
    let deepseek = web_id(&providers, WebProviderKind::DeepSeek).await?;
    providers.update_web(exa, web_key("sk-exa")).await?;
    let before = state(&providers).await;
    let keys = dir.keys()?;
    let path = dir.settings().display().to_string();

    fs::create_dir(dir.staged())?;
    let created = providers.create(new_provider("backup", "sk-2")).await;
    assert_store_error("create", created, &path);
    assert_eq!(dir.keys()?, keys, "create is rolled back");
    let updated = providers.update(id, key("sk-2")).await;
    assert_store_error("update", updated, &path);
    assert_eq!(dir.keys()?, keys, "update is rolled back");
    assert_store_error("delete", providers.delete(id).await, &path);
    assert_eq!(dir.keys()?, keys, "delete is rolled back");
    for (web, next) in [(exa, "sk-2"), (exa, ""), (deepseek, "sk-2")] {
        let updated = providers.update_web(web, web_key(next)).await;
        assert_store_error("update_web", updated, &path);
        assert_eq!(dir.keys()?, keys, "update_web to {next:?} is rolled back");
    }
    assert_eq!(state(&providers).await, before, "memory is unchanged");

    fs::remove_dir(dir.staged())?;
    assert_eq!(
        state(&service(&dir)?).await,
        before,
        "the files are unchanged"
    );
    Ok(())
}

#[tokio::test]
async fn a_started_update_finishes_when_its_caller_is_dropped() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let id = providers.create(new_provider("main", "sk-1")).await?.id;

    let mut update = Box::pin(providers.update(
        id,
        UpdateProviderInput {
            name: Some("Renamed".to_owned()),
            ..key("sk-2")
        },
    ));
    assert!(
        futures::poll!(update.as_mut()).is_pending(),
        "the update has started"
    );
    drop(update);

    let listed = providers.list().await;
    assert_eq!(listed[0].name, "Renamed", "the settings are updated");
    assert_eq!(listed[0].api_key, "sk-2", "the key is updated");
    assert_eq!(service(&dir)?.list().await, listed, "the files hold both");
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_key_and_settings_updates_are_all_kept() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.seed_defaults().await?;
    let rekeyed = providers
        .create(new_provider("rekeyed", "sk-old"))
        .await?
        .id;
    let deleted = providers
        .create(new_provider("deleted", "sk-gone"))
        .await?
        .id;
    let native = web_id(&providers, WebProviderKind::Native).await?;
    let exa = web_id(&providers, WebProviderKind::Exa).await?;
    let deepseek = web_id(&providers, WebProviderKind::DeepSeek).await?;

    let identifiers = ["a", "b", "c", "d"];
    let created = future::join_all(
        identifiers.map(|identifier| providers.create(new_provider(identifier, identifier))),
    );
    let order = [deepseek, exa, native];
    let (created, new_key, new_name, removed, exa_key, deepseek_key, ordered) = tokio::join!(
        created,
        providers.update(rekeyed, key("sk-new")),
        providers.update(
            rekeyed,
            UpdateProviderInput {
                name: Some("Renamed".to_owned()),
                ..Default::default()
            }
        ),
        providers.delete(deleted),
        providers.update_web(exa, web_key("sk-exa")),
        providers.update_web(deepseek, web_key("sk-deepseek")),
        providers.set_web_order(WebFunction::Fetch, &order),
    );
    let created: Vec<_> = created.into_iter().collect::<Result<_, _>>()?;
    new_key?;
    new_name?;
    removed?;
    exa_key?;
    deepseek_key?;
    ordered?;

    let mut keys = rows([
        (format!("provider:{rekeyed}"), "sk-new"),
        ("web:exa".to_owned(), "sk-exa"),
        ("web:deepseek".to_owned(), "sk-deepseek"),
    ]);
    for provider in created {
        keys.insert(format!("provider:{}", provider.id), provider.identifier);
    }
    assert_eq!(dir.keys()?, keys, "every key is kept");
    let (listed, web) = state(&providers).await;
    let renamed = listed.iter().find(|view| view.id == rekeyed);
    assert_eq!(
        renamed.map(|view| (view.name.as_str(), view.api_key.as_str())),
        Some(("Renamed", "sk-new")),
        "both updates of one provider are kept"
    );
    assert_eq!(
        web.iter().map(|web| web.fetch_rank).collect::<Vec<_>>(),
        [2, 1, 0],
        "the order is kept"
    );
    assert_eq!(
        state(&service(&dir)?).await,
        (listed, web),
        "the files hold the state in memory"
    );
    Ok(())
}
