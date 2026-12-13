use std::fs;
use std::io;
use std::path::Path;

use axum::Router;
use lemma_session::SessionService;
use sqlx::SqlitePool;

use crate::engine_open_error::EngineOpenError;
use crate::secrets::Secrets;

/// The Connect services over one SQLite database, with the secrets, the
/// database, and the workspaces under one data directory.
#[derive(Debug)]
pub struct Engine {
    router: Router,
    db: SqlitePool,
}

impl Engine {
    /// Opens the engine over `data_dir`: loads `secrets.json`, generating it
    /// only when the file is absent (written to a staged file readable only
    /// by its owner on Unix, then renamed into place), opens and migrates
    /// `lemma.db`, and rebuilds `session_index` from `sessions/*.jsonl`.
    /// An existing `secrets.json` that cannot be read fails the open and stays
    /// untouched, since replacing it would make every sealed API key
    /// unreadable. Turns run tools in the session's directory, or else in its
    /// workspace under `workspaces/`.
    ///
    /// # Errors
    ///
    /// [`EngineOpenError`] naming the startup step that failed.
    pub async fn open(data_dir: &Path) -> Result<Self, EngineOpenError> {
        let secrets = load_or_create_secrets(data_dir)?;
        let db = lemma_db::open(&data_dir.join("lemma.db"))
            .await
            .map_err(|e| match e {
                sqlx::Error::Migrate(migrate) => EngineOpenError::Migration(*migrate),
                other => EngineOpenError::Database(other),
            })?;
        SessionService::new(db.clone(), data_dir)
            .rebuild_index()
            .await
            .map_err(EngineOpenError::SessionIndex)?;
        let router = lemma_rpc::router(db.clone(), &secrets.secret_key, data_dir);
        Ok(Self { router, db })
    }

    /// The Connect router serving the engine's services.
    pub fn router(&self) -> Router {
        self.router.clone()
    }

    /// Closes the database pool; call it after the host stops serving.
    pub async fn close(self) {
        self.db.close().await;
    }
}

fn load_or_create_secrets(data_dir: &Path) -> Result<Secrets, EngineOpenError> {
    let path = data_dir.join("secrets.json");
    match fs::read_to_string(&path) {
        Ok(raw) => serde_json::from_str(&raw).map_err(EngineOpenError::SecretsJson),
        Err(e) if e.kind() == io::ErrorKind::NotFound => create_secrets(data_dir, &path)
            .map_err(|e| EngineOpenError::Secrets(format!("create {}: {e}", path.display()))),
        Err(e) => Err(EngineOpenError::Secrets(format!(
            "read {}: {e}",
            path.display()
        ))),
    }
}

fn create_secrets(data_dir: &Path, path: &Path) -> io::Result<Secrets> {
    #[cfg(unix)]
    use std::os::unix::fs::OpenOptionsExt;

    use rand::RngExt;

    let secrets = Secrets {
        secret_key: hex::encode(rand::rng().random::<[u8; 32]>()),
    };
    fs::create_dir_all(data_dir)?;
    let staged = path.with_extension("json.tmp");
    let mut options = fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    options.mode(0o600);
    let mut file = options.open(&staged)?;
    serde_json::to_writer(&mut file, &secrets)?;
    file.sync_all()?;
    fs::rename(&staged, path)?;
    Ok(secrets)
}
