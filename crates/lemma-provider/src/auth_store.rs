use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rusqlite::{Connection, TransactionBehavior};
use tokio::task;

use crate::provider_error::ProviderError;
use crate::web_provider_kind::WebProviderKind;

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS credentials (
    id TEXT PRIMARY KEY NOT NULL,
    secret TEXT NOT NULL
);";
const SELECT: &str = "SELECT id, secret FROM credentials";
const UPSERT: &str = "INSERT INTO credentials (id, secret) VALUES (?1, ?2)
    ON CONFLICT(id) DO UPDATE SET secret = excluded.secret";
const DELETE: &str = "DELETE FROM credentials WHERE id = ?1";

/// The API keys of `auth.db`, held in memory and stored in plaintext in a SQLite file that only
/// its owner can access on Unix. An unset key has no row, removed or replaced keys are overwritten
/// with zeroes via `secure_delete`, and the first key set creates the file.
pub(crate) struct AuthStore {
    path: PathBuf,
    secrets: BTreeMap<String, String>,
}

/// The replacement of one key; an empty `previous` or `next` stands for an unset key.
pub(crate) struct SecretChange {
    id: String,
    previous: String,
    next: String,
}

impl AuthStore {
    /// Loads `path`, or starts without keys and without creating the file when it is missing.
    ///
    /// # Errors
    ///
    /// [`ProviderError::Store`] naming `path` when the file cannot be opened or read; its content
    /// is left as it was.
    pub(crate) fn open(path: PathBuf) -> Result<Self, ProviderError> {
        let secrets = load(&path).map_err(|e| with_path("open", &path, &e))?;
        Ok(Self { path, secrets })
    }

    /// The key stored under `id`, empty when unset.
    pub(crate) fn secret(&self, id: &str) -> String {
        self.secrets.get(id).cloned().unwrap_or_default()
    }

    /// The change that stores `next` under `id`, or `None` when `next` is already stored.
    pub(crate) fn change(&self, id: String, next: String) -> Option<SecretChange> {
        let previous = self.secret(&id);
        (previous != next).then_some(SecretChange { id, previous, next })
    }

    /// Writes all `changes` to the file in one SQLite transaction and leaves memory as it is until
    /// [`Self::apply`]. No change leaves the file alone.
    ///
    /// # Errors
    ///
    /// [`io::Error`] naming the file when it cannot be written; it then keeps every key.
    pub(crate) async fn write(&self, changes: &[SecretChange]) -> io::Result<()> {
        self.store(changes, |change| &change.next).await
    }

    /// Makes written `changes` current in memory.
    pub(crate) fn apply(&mut self, changes: Vec<SecretChange>) {
        for change in changes {
            if change.next.is_empty() {
                self.secrets.remove(&change.id);
            } else {
                self.secrets.insert(change.id, change.next);
            }
        }
    }

    /// Restores every key that the written `changes` replaced in the file, in one SQLite
    /// transaction. Returns `cause`, the error that required it, extended by the error of the
    /// restoration when that fails too.
    pub(crate) async fn roll_back(&self, changes: &[SecretChange], cause: io::Error) -> io::Error {
        match self.store(changes, |change| &change.previous).await {
            Ok(()) => cause,
            Err(e) => io::Error::other(format!("{cause}; roll back: {e}")),
        }
    }

    async fn store(
        &self,
        changes: &[SecretChange],
        secret: impl Fn(&SecretChange) -> &String,
    ) -> io::Result<()> {
        if changes.is_empty() {
            return Ok(());
        }
        let rows: Vec<_> = changes
            .iter()
            .map(|change| (change.id.clone(), secret(change).clone()))
            .collect();
        let path = self.path.clone();
        task::spawn_blocking(move || {
            store_rows(&path, &rows).map_err(|e| with_path("write", &path, &e))
        })
        .await?
    }
}

/// The id under which the key of a model provider's endpoint is stored.
pub(crate) fn endpoint_credential_id(endpoint_id: &str) -> String {
    format!("endpoint:{endpoint_id}")
}

/// The id under which the key of a web provider is stored.
pub(crate) fn web_credential_id(kind: WebProviderKind) -> String {
    format!("web:{}", kind.as_str())
}

fn load(path: &Path) -> io::Result<BTreeMap<String, String>> {
    if !fs::exists(path)? {
        return Ok(BTreeMap::new());
    }
    let connection = connect(path)?;
    let mut select = connection.prepare(SELECT).map_err(io::Error::other)?;
    select
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .and_then(Iterator::collect)
        .map_err(io::Error::other)
}

fn store_rows(path: &Path, rows: &[(String, String)]) -> io::Result<()> {
    let mut connection = connect(path)?;
    let store = |connection: &mut Connection| {
        let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
        for (id, secret) in rows {
            if secret.is_empty() {
                transaction.execute(DELETE, [id])?;
            } else {
                transaction.execute(UPSERT, [id, secret])?;
            }
        }
        transaction.commit()
    };
    store(&mut connection).map_err(io::Error::other)
}

fn connect(path: &Path) -> io::Result<Connection> {
    #[cfg(unix)]
    restrict_to_owner(path)?;
    let connection = Connection::open(path).map_err(io::Error::other)?;
    connection
        .pragma_update(None, "secure_delete", "ON")
        .map_err(io::Error::other)?;
    connection.execute_batch(SCHEMA).map_err(io::Error::other)?;
    Ok(connection)
}

/// Creates `path` when it is missing, so that SQLite never creates it with wider permissions.
#[cfg(unix)]
fn restrict_to_owner(path: &Path) -> io::Result<()> {
    use std::fs::{File, Permissions};
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let created = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path);
    if let Err(e) = created
        && e.kind() != io::ErrorKind::AlreadyExists
    {
        return Err(e);
    }
    if path.is_file() {
        fs::set_permissions(path, Permissions::from_mode(0o600))?;
    }
    Ok(())
}

fn with_path(action: &str, path: &Path, error: &io::Error) -> io::Error {
    io::Error::new(
        error.kind(),
        format!("{action} {}: {error}", path.display()),
    )
}

#[cfg(test)]
mod tests {
    use std::env;
    use std::error::Error;

    use uuid::Uuid;

    use super::*;

    #[tokio::test]
    async fn a_failed_roll_back_reports_both_errors() -> Result<(), Box<dyn Error>> {
        let path = env::temp_dir().join(format!("lemma-auth-{}", Uuid::new_v4()));
        let store = AuthStore::open(path.clone())?;
        let change = store
            .change("web:exa".to_owned(), "sk-exa".to_owned())
            .ok_or("no change")?;
        fs::create_dir(&path)?;

        let error = store
            .roll_back(&[change], io::Error::other("providers.json is read-only"))
            .await
            .to_string();
        fs::remove_dir(&path)?;

        assert!(
            error.starts_with("providers.json is read-only; roll back: "),
            "the cause comes first: {error}"
        );
        assert!(
            error.contains(&path.display().to_string()),
            "the restoration names its file: {error}"
        );
        Ok(())
    }
}
