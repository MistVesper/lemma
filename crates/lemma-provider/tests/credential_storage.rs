//! API keys in `auth.db` beside `providers.json` in a temporary data directory.

mod common;

use std::collections::BTreeMap;
use std::error::Error;
use std::path::PathBuf;
use std::{env, fs, io};

use futures::future;
use lemma_ai::LlmClient;
use lemma_core::{ApiFormat, format_endpoint_id};
use lemma_provider::{
    CreateProviderInput, ProviderError, ProviderService, ProviderView, UpdateEndpointInput,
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

type Keys = BTreeMap<String, String>;
type State = (Vec<ProviderView>, Vec<WebProviderView>);

fn service(dir: &TempDir) -> Result<ProviderService, ProviderError> {
    let transport = FakeNetwork::offline().transport();
    ProviderService::open(&dir.0, LlmClient::new(transport.clone()), transport)
}

async fn state(providers: &ProviderService) -> State {
    (providers.list().await, providers.list_web().await)
}

fn new_provider(id: &str, api_key: &str) -> CreateProviderInput {
    CreateProviderInput {
        api_format: ApiFormat::OpenAiChatCompletions,
        id: id.to_owned(),
        name: String::new(),
        base_url: "https://api.example.com".to_owned(),
        api_key: api_key.to_owned(),
        api_path: String::new(),
        models: Vec::new(),
    }
}

fn key(api_key: &str) -> UpdateEndpointInput {
    UpdateEndpointInput {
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

/// The endpoint of the provider `id` that [`new_provider`] creates.
fn endpoint(id: &str) -> String {
    format_endpoint_id(id, ApiFormat::OpenAiChatCompletions)
}

fn row(id: &str) -> String {
    format!("endpoint:{id}:openai-chat-completions")
}

/// Gives the custom provider `id` a second endpoint with the key `api_key`.
async fn add_keyed_endpoint(
    providers: &ProviderService,
    id: &str,
    api_key: &str,
) -> Result<(), ProviderError> {
    let api_format = ApiFormat::AnthropicMessages;
    providers
        .add_endpoint(id, api_format, "https://api.example.com")
        .await?;
    providers
        .update_endpoint(&format_endpoint_id(id, api_format), key(api_key))
        .await?;
    Ok(())
}

fn rows<const N: usize>(rows: [(String, &str); N]) -> Keys {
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
    providers.create(new_provider("keyless", "")).await?;
    let native = WebProviderKind::Native;
    let native = providers.update_web(native, web_key("sk-native")).await?;
    providers
        .update_endpoint(&endpoint("keyless"), key(""))
        .await?;
    assert_eq!(native.api_key, "", "native fetch has no key");
    assert!(!dir.auth().exists(), "no key is set");

    providers
        .update_endpoint(&endpoint("keyless"), key("sk-first"))
        .await?;

    let stored = rows([(row("keyless"), "sk-first")]);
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
    providers.create(new_provider("cleared", "sk-1")).await?;
    providers.create(new_provider("deleted", "sk-2")).await?;
    providers.create(new_provider("kept", "sk-3")).await?;
    let exa = WebProviderKind::Exa;
    providers.update_web(exa, web_key("sk-exa")).await?;
    let all = rows([
        (row("cleared"), "sk-1"),
        (row("deleted"), "sk-2"),
        (row("kept"), "sk-3"),
        ("web:exa".to_owned(), "sk-exa"),
    ]);
    assert_eq!(dir.keys()?, all, "every key has a row");

    providers
        .update_endpoint(&endpoint("cleared"), key(""))
        .await?;
    providers.delete("deleted").await?;
    providers.update_web(exa, web_key("")).await?;

    let left = rows([(row("kept"), "sk-3")]);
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
    let cleared_secret = "sk-cleared-zero-check-0123456789abcdef";
    let deleted_secret = "sk-deleted-zero-check-0123456789abcdef";
    let replaced_secret = "sk-replaced-zero-check-0123456789abcdef";
    let web_secret = "sk-web-zero-check-0123456789abcdef";
    let replacement_secret = "sk-replacement-check-0123456789abcdef";

    providers
        .create(new_provider("cleared", cleared_secret))
        .await?;
    providers
        .create(new_provider("deleted", deleted_secret))
        .await?;
    providers
        .create(new_provider("replaced", replaced_secret))
        .await?;
    let exa = WebProviderKind::Exa;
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

    providers
        .update_endpoint(&endpoint("cleared"), key(""))
        .await?;
    providers.delete("deleted").await?;
    providers
        .update_endpoint(&endpoint("replaced"), key(replacement_secret))
        .await?;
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
    providers.create(new_provider("main", "sk")).await?;
    fs::remove_file(dir.auth())?;

    providers
        .update_endpoint(&endpoint("main"), key("sk"))
        .await?;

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
    providers.create(new_provider("main", "")).await?;
    let exa = WebProviderKind::Exa;
    let before = state(&providers).await;
    let settings = fs::read(dir.settings())?;

    fs::create_dir(dir.auth())?;
    let created = providers.create(new_provider("backup", "sk")).await;
    let updated = providers
        .update_endpoint(&endpoint("main"), key("sk"))
        .await;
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
    providers.create(new_provider("main", "sk-1")).await?;
    let exa = WebProviderKind::Exa;
    let deepseek = WebProviderKind::DeepSeek;
    providers.update_web(exa, web_key("sk-exa")).await?;
    let before = state(&providers).await;
    let keys = dir.keys()?;
    let path = dir.settings().display().to_string();

    fs::create_dir(dir.staged())?;
    let created = providers.create(new_provider("backup", "sk-2")).await;
    assert_store_error("create", created, &path);
    assert_eq!(dir.keys()?, keys, "create is rolled back");
    let updated = providers
        .update_endpoint(&endpoint("main"), key("sk-2"))
        .await;
    assert_store_error("update", updated, &path);
    assert_eq!(dir.keys()?, keys, "update is rolled back");
    assert_store_error("delete", providers.delete("main").await, &path);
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
    providers.create(new_provider("main", "sk-1")).await?;
    let main = endpoint("main");

    let mut update = Box::pin(providers.update_endpoint(
        &main,
        UpdateEndpointInput {
            api_path: Some("/next".to_owned()),
            ..key("sk-2")
        },
    ));
    assert!(
        futures::poll!(update.as_mut()).is_pending(),
        "the update has started"
    );
    drop(update);

    let listed = providers.list().await;
    let updated = listed.last().ok_or("no provider")?;
    assert_eq!(updated.endpoints[0].api_path, "/next", "the settings");
    assert_eq!(updated.endpoints[0].api_key, "sk-2", "the key");
    assert_eq!(service(&dir)?.list().await, listed, "the files hold both");
    Ok(())
}

/// Every key of `main`, a custom provider with two endpoints, and of `openai`, beside the keys of
/// other providers.
async fn keyed_providers(providers: &ProviderService) -> Result<Keys, ProviderError> {
    providers.create(new_provider("main", "sk-main-1")).await?;
    add_keyed_endpoint(providers, "main", "sk-main-2").await?;
    providers.create(new_provider("main-2", "sk-kept")).await?;
    for (id, secret) in [
        ("openai:openai-responses", "sk-openai-1"),
        ("openai:openai-chat-completions", "sk-openai-2"),
    ] {
        providers.update_endpoint(id, key(secret)).await?;
    }
    providers
        .update_web(WebProviderKind::Exa, web_key("sk-exa"))
        .await?;
    Ok(rows([
        (row("main"), "sk-main-1"),
        ("endpoint:main:anthropic-messages".to_owned(), "sk-main-2"),
        (row("main-2"), "sk-kept"),
        ("endpoint:openai:openai-responses".to_owned(), "sk-openai-1"),
        (row("openai"), "sk-openai-2"),
        ("web:exa".to_owned(), "sk-exa"),
    ]))
}

#[tokio::test]
async fn a_reset_removes_the_entry_and_every_key_of_the_provider() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let untouched = providers.list().await;
    let mut keys = keyed_providers(&providers).await?;
    assert_eq!(dir.keys()?, keys);

    let reset = providers.reset("openai").await?;

    assert_eq!(reset, untouched[0], "the preset without keys");
    assert!(!reset.resettable, "nothing is left to reset");
    keys.retain(|id, _| !id.starts_with("endpoint:openai:"));
    assert_eq!(dir.keys()?, keys, "only its keys are removed");
    let bytes = fs::read(dir.auth())?;
    for secret in ["sk-openai-1", "sk-openai-2"] {
        assert!(!contains_bytes(&bytes, secret.as_bytes()), "{secret}");
    }
    let settings = fs::read_to_string(dir.settings())?;
    assert!(!settings.contains("\"openai\""), "{settings}");
    assert_eq!(state(&service(&dir)?).await, state(&providers).await);
    Ok(())
}

#[tokio::test]
async fn a_key_without_stored_settings_is_resettable() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let id = "openai:openai-responses";
    service(&dir)?.update_endpoint(id, key("sk")).await?;
    fs::remove_file(dir.settings())?;

    let providers = service(&dir)?;
    let listed = providers.list().await;
    assert!(listed[0].resettable, "{:?}", listed[0]);
    assert_eq!(listed[0].endpoints[0].api_key, "sk");

    assert!(!providers.reset("openai").await?.resettable);
    assert_eq!(dir.keys()?, Keys::new());
    Ok(())
}

#[tokio::test]
async fn deleting_a_provider_or_an_endpoint_removes_exactly_its_keys() -> Result<(), Box<dyn Error>>
{
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let mut keys = keyed_providers(&providers).await?;

    providers.remove_endpoint("main:anthropic-messages").await?;
    keys.remove("endpoint:main:anthropic-messages");
    assert_eq!(dir.keys()?, keys, "the key of the removed endpoint");

    add_keyed_endpoint(&providers, "main", "sk-main-3").await?;
    providers.delete("main").await?;
    keys.remove(&row("main"));
    assert_eq!(dir.keys()?, keys, "every key of the deleted provider");

    let recreated = providers.create(new_provider("main", "")).await?;
    assert_eq!(recreated.endpoints[0].api_key, "", "no key comes back");
    Ok(())
}

#[tokio::test]
async fn a_failed_providers_json_write_restores_every_removed_key() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let keys = keyed_providers(&providers).await?;
    let before = state(&providers).await;
    let path = dir.settings().display().to_string();

    fs::create_dir(dir.staged())?;
    assert_store_error("reset", providers.reset("openai").await, &path);
    assert_eq!(dir.keys()?, keys, "reset is rolled back");
    assert_store_error("delete", providers.delete("main").await, &path);
    assert_eq!(dir.keys()?, keys, "delete is rolled back");
    let removed = providers.remove_endpoint("main:anthropic-messages").await;
    assert_store_error("remove_endpoint", removed, &path);
    assert_eq!(dir.keys()?, keys, "remove_endpoint is rolled back");
    assert_eq!(state(&providers).await, before, "memory is unchanged");

    fs::remove_dir(dir.staged())?;
    assert_eq!(state(&service(&dir)?).await, before, "so are the files");
    Ok(())
}

#[tokio::test]
async fn a_batch_of_keys_is_removed_completely_or_not_at_all() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    let keys = keyed_providers(&providers).await?;
    let before = state(&providers).await;
    let database = Connection::open(dir.auth())?;
    database.execute_batch(
        "CREATE TRIGGER refuse BEFORE DELETE ON credentials
         WHEN OLD.secret IN ('sk-main-2', 'sk-openai-2')
         BEGIN SELECT RAISE(ABORT, 'refused'); END",
    )?;

    assert_store_error("reset", providers.reset("openai").await, "refused");
    assert_store_error("delete", providers.delete("main").await, "refused");

    assert_eq!(dir.keys()?, keys, "no key is removed alone");
    assert_eq!(state(&providers).await, before, "memory is unchanged");
    database.execute_batch("DROP TRIGGER refuse")?;
    providers.reset("openai").await?;
    providers.delete("main").await?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_key_and_settings_updates_are_all_kept() -> Result<(), Box<dyn Error>> {
    let dir = TempDir::new()?;
    let providers = service(&dir)?;
    providers.create(new_provider("rekeyed", "sk-old")).await?;
    providers.create(new_provider("deleted", "sk-gone")).await?;
    let native = WebProviderKind::Native;
    let exa = WebProviderKind::Exa;
    let deepseek = WebProviderKind::DeepSeek;

    let created =
        future::join_all(["a", "b", "c", "d"].map(|id| providers.create(new_provider(id, id))));
    let main = endpoint("rekeyed");
    let order = [deepseek, exa, native];
    let (created, new_key, new_name, removed, exa_key, deepseek_key, ordered) = tokio::join!(
        created,
        providers.update_endpoint(&main, key("sk-new")),
        providers.update_provider("rekeyed", "Renamed"),
        providers.delete("deleted"),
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
        (row("rekeyed"), "sk-new"),
        ("web:exa".to_owned(), "sk-exa"),
        ("web:deepseek".to_owned(), "sk-deepseek"),
    ]);
    for provider in created {
        keys.insert(row(&provider.id), provider.id);
    }
    assert_eq!(dir.keys()?, keys, "every key is kept");
    let (listed, web) = state(&providers).await;
    let renamed = listed.iter().find(|view| view.id == "rekeyed");
    assert_eq!(
        renamed.map(|view| (view.name.as_str(), view.endpoints[0].api_key.as_str())),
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
