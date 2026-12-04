use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::Router;
use axum::body::{Body, BodyDataStream};
use axum::http::Request;
use serde::Deserialize;
use serde_json::{Error as JsonError, json};
use sqlx::SqlitePool;
use sqlx::migrate::MigrateError;
use thiserror::Error;
use tokio::sync::Mutex as AsyncMutex;

use crate::db;
use crate::rpc;

type OpenBodies = HashMap<u32, Arc<AsyncMutex<BodyDataStream>>>;

/// The Connect services over one data directory, served in process: a request returns its response head at once, and
/// the caller pulls the body chunk by chunk, so a slow reader holds back a streaming RPC instead of buffering it.
#[derive(Debug)]
pub struct Engine {
    router: Router,
    database: SqlitePool,
    bodies: Mutex<OpenBodies>,
    next_body: AtomicU32,
}

/// Status and headers of a response whose body [`Engine::read`] reads under `body`.
#[derive(Debug)]
pub struct ResponseHead {
    pub body: u32,
    pub status: u16,
    pub headers: Vec<(String, String)>,
}

/// Failures of [`Engine::open`], by startup step.
#[derive(Debug, Error)]
pub enum EngineOpenError {
    /// The data directory could not be created or `secrets.json` written.
    #[error("{0}")]
    Secrets(String),
    #[error("secrets.json: {0}")]
    SecretsJson(JsonError),
    #[error("open lemma.db: {0}")]
    Database(sqlx::Error),
    #[error("migrate lemma.db: {0}")]
    Migration(MigrateError),
}

#[derive(Debug, Error)]
pub enum EngineRequestError {
    /// The method, path, or a header is not valid HTTP.
    #[error("invalid request: {0}")]
    InvalidRequest(String),
    #[error("no open response body {0}")]
    UnknownBody(u32),
    #[error("response body: {0}")]
    Body(String),
}

impl Engine {
    /// Opens the engine over `data_dir`: loads `secrets.json`, generating it on first run, and opens and migrates
    /// `lemma.db`. Turns run tools in the session's directory, or else in its workspace under `workspaces/`.
    ///
    /// # Errors
    ///
    /// [`EngineOpenError`] naming the startup step that failed.
    pub async fn open(data_dir: &Path) -> Result<Self, EngineOpenError> {
        let secret_key = load_or_create_secret_key(data_dir)?;
        let database = db::open(&data_dir.join("lemma.db")).await.map_err(|e| match e {
            sqlx::Error::Migrate(migrate) => EngineOpenError::Migration(*migrate),
            other => EngineOpenError::Database(other),
        })?;
        Ok(Self::new(rpc::router(database.clone(), &secret_key, data_dir.join("workspaces")), database))
    }

    /// Serves `router`, whose services share `database`.
    pub fn new(router: Router, database: SqlitePool) -> Self {
        Self { router, database, bodies: Mutex::default(), next_body: AtomicU32::new(1) }
    }

    /// The Connect router, for hosts that serve it on a listener.
    pub fn router(&self) -> Router {
        self.router.clone()
    }

    /// Sends one request through the router and opens its response body.
    ///
    /// # Errors
    ///
    /// [`EngineRequestError::InvalidRequest`].
    pub async fn request(
        &self,
        method: &str,
        path: &str,
        headers: &[(String, String)],
        body: Vec<u8>,
    ) -> Result<ResponseHead, EngineRequestError> {
        use tower::ServiceExt;

        let mut request = Request::builder().method(method).uri(path);
        for (name, value) in headers {
            request = request.header(name, value);
        }
        let request = request.body(Body::from(body)).map_err(|e| EngineRequestError::InvalidRequest(e.to_string()))?;
        let Ok(response) = self.router.clone().oneshot(request).await;
        let (parts, body) = response.into_parts();
        let id = self.next_body.fetch_add(1, Ordering::Relaxed);
        self.bodies().insert(id, Arc::new(AsyncMutex::new(body.into_data_stream())));
        let mut head = ResponseHead { body: id, status: parts.status.as_u16(), headers: Vec::new() };
        for (name, value) in &parts.headers {
            head.headers.push((name.as_str().to_owned(), String::from_utf8_lossy(value.as_bytes()).into_owned()));
        }
        Ok(head)
    }

    /// Reads the next chunk of an open response body; `None` marks its end. The end and a failure close the body.
    ///
    /// # Errors
    ///
    /// [`EngineRequestError::UnknownBody`] when `body` is not open; [`EngineRequestError::Body`] when it fails.
    pub async fn read(&self, body: u32) -> Result<Option<Vec<u8>>, EngineRequestError> {
        use futures::StreamExt;

        let stream = self.bodies().get(&body).cloned().ok_or(EngineRequestError::UnknownBody(body))?;
        let next = stream.lock().await.next().await;
        if !matches!(next, Some(Ok(_))) {
            self.bodies().remove(&body);
        }
        next.transpose().map(|chunk| chunk.map(Vec::from)).map_err(|e| EngineRequestError::Body(e.to_string()))
    }

    /// Closes an open response body before its end; an unknown id is ignored.
    pub fn cancel(&self, body: u32) {
        self.bodies().remove(&body);
    }

    /// Closes the database: later requests fail, and a second call does nothing.
    pub async fn close(&self) {
        self.database.close().await;
    }

    fn bodies(&self) -> MutexGuard<'_, OpenBodies> {
        self.bodies.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Deserialize)]
struct Secrets {
    secret_key: String,
}

fn load_or_create_secret_key(data_dir: &Path) -> Result<String, EngineOpenError> {
    use rand::RngExt;

    let path = data_dir.join("secrets.json");
    if let Ok(raw) = fs::read_to_string(&path) {
        let secrets: Secrets = serde_json::from_str(&raw).map_err(EngineOpenError::SecretsJson)?;
        return Ok(secrets.secret_key);
    }
    let secret_key = hex::encode(rand::rng().random::<[u8; 32]>());
    fs::create_dir_all(data_dir)
        .map_err(|e| EngineOpenError::Secrets(format!("create {}: {e}", data_dir.display())))?;
    fs::write(&path, json!({ "secret_key": secret_key }).to_string())
        .map_err(|e| EngineOpenError::Secrets(format!("write {}: {e}", path.display())))?;
    Ok(secret_key)
}
