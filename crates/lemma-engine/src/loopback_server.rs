use std::io;
use std::path::Path;
use std::sync::Arc;

use axum::Router;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use lemma_exec::adapter::{HttpConnector, ReqwestTransport};
use lemma_exec::tool::CancelToken;
use rand::RngExt;
use subtle::ConstantTimeEq;
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::agent::Agent;
use crate::engine::Engine;
use crate::engine_open_error::EngineOpenError;
use crate::loopback_host::require_loopback_host;

const DESKTOP_ORIGIN: &str = "app://lemma";
const ALLOW_METHODS: &str = "POST, GET, OPTIONS";
const ALLOW_HEADERS: &str =
    "authorization, content-type, connect-protocol-version, connect-timeout-ms";
const EXPOSE_HEADERS: &str = "connect-content-encoding, grpc-status, grpc-message";

type HostAgent = Agent<HttpConnector<ReqwestTransport>, ReqwestTransport>;

/// Loopback-bound HTTP server hosting an [`Engine`] on `127.0.0.1:<port>`
/// behind loopback `Host` verification and a per-launch 256-bit Bearer token.
#[derive(Debug)]
pub struct LoopbackServer {
    port: u16,
    token: String,
    shutdown: CancelToken,
    agent: Arc<HostAgent>,
    running: Mutex<Option<RunningServer>>,
}

#[derive(Debug)]
struct RunningServer {
    engine: Engine,
    server: JoinHandle<io::Result<()>>,
}

impl LoopbackServer {
    /// Opens an [`Engine`] over `data_dir` and serves it on an OS-assigned
    /// `127.0.0.1` loopback port protected by a random 256-bit Bearer token.
    ///
    /// # Errors
    ///
    /// [`EngineOpenError`] when opening `data_dir` or binding `127.0.0.1:0` fails.
    pub async fn start(data_dir: &Path) -> Result<Self, EngineOpenError> {
        let engine = Engine::open(data_dir).await?;
        let listener = TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| EngineOpenError::Bind(e.to_string()))?;
        let port = listener
            .local_addr()
            .map_err(|e| EngineOpenError::Bind(e.to_string()))?
            .port();
        let token = hex::encode(rand::rng().random::<[u8; 32]>());
        let shutdown = CancelToken::new();
        let agent = engine.shutdown_handle();
        let app = authenticated_router(engine.router(), Arc::from(token.as_str()));
        let stop = shutdown.clone();
        let server = tokio::spawn(async move {
            axum::serve(listener, app)
                .with_graceful_shutdown(async move { stop.cancelled().await })
                .await
        });
        Ok(Self {
            port,
            token,
            shutdown,
            agent,
            running: Mutex::new(Some(RunningServer { engine, server })),
        })
    }

    /// TCP port bound on `127.0.0.1`.
    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    /// Hex-encoded 256-bit Bearer token required on every request.
    #[must_use]
    pub fn token(&self) -> &str {
        &self.token
    }

    /// Base URL (`http://127.0.0.1:<port>`) of this server.
    #[must_use]
    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}", self.port)
    }

    /// Immediately aborts active turns, closes all open server-streaming watchers,
    /// and signals the HTTP listener to stop accepting connections.
    pub fn shutdown(&self) {
        self.agent.shutdown();
        self.shutdown.cancel_immediate();
    }

    /// Stops the HTTP listener, closes the database pool, and releases `lemma.lock`;
    /// idempotent on repeated calls.
    pub async fn close(&self) {
        self.shutdown();
        if let Some(running) = self.running.lock().await.take() {
            let _ = running.server.await;
            running.engine.close().await;
        }
    }
}

impl Drop for LoopbackServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

fn authenticated_router(router: Router, expected_token: Arc<str>) -> Router {
    router
        .layer(middleware::from_fn_with_state(
            expected_token,
            require_bearer_and_cors,
        ))
        .layer(middleware::from_fn(require_loopback_host))
}

async fn require_bearer_and_cors(
    State(expected_token): State<Arc<str>>,
    request: Request,
    next: Next,
) -> Response {
    let is_desktop_origin = match request.headers().get(header::ORIGIN) {
        Some(origin) if origin.as_bytes() == DESKTOP_ORIGIN.as_bytes() => true,
        Some(_) => return StatusCode::FORBIDDEN.into_response(),
        None => false,
    };

    if is_desktop_origin && request.method() == Method::OPTIONS {
        let mut response = StatusCode::NO_CONTENT.into_response();
        apply_desktop_cors(response.headers_mut(), true);
        return response;
    }

    if !has_valid_bearer(&request, &expected_token) {
        return StatusCode::UNAUTHORIZED.into_response();
    }

    let mut response = next.run(request).await;
    if is_desktop_origin {
        apply_desktop_cors(response.headers_mut(), false);
    }
    response
}

fn has_valid_bearer(request: &Request, expected_token: &str) -> bool {
    let Some(raw) = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
    else {
        return false;
    };
    let Some(provided) = raw.strip_prefix("Bearer ") else {
        return false;
    };
    if provided.len() != expected_token.len() {
        return false;
    }
    provided.as_bytes().ct_eq(expected_token.as_bytes()).into()
}

fn apply_desktop_cors(headers: &mut HeaderMap, preflight: bool) {
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        HeaderValue::from_static(DESKTOP_ORIGIN),
    );
    if preflight {
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_METHODS,
            HeaderValue::from_static(ALLOW_METHODS),
        );
        headers.insert(
            header::ACCESS_CONTROL_ALLOW_HEADERS,
            HeaderValue::from_static(ALLOW_HEADERS),
        );
        headers.insert(
            "access-control-allow-private-network",
            HeaderValue::from_static("true"),
        );
        headers.insert(
            header::ACCESS_CONTROL_MAX_AGE,
            HeaderValue::from_static("86400"),
        );
    } else {
        headers.insert(
            header::ACCESS_CONTROL_EXPOSE_HEADERS,
            HeaderValue::from_static(EXPOSE_HEADERS),
        );
    }
}
