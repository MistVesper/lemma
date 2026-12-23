use std::io;

use axum::routing::get;
use axum::{Router, middleware};
use lemma_engine::Engine;
use tokio::net::TcpListener;

use crate::loopback_host::require_loopback_host;
use crate::rpc;
use crate::same_origin::require_same_origin;
use crate::web;

/// Serves `engine` on the `/rpc` WebSocket and the web build on every other
/// path, answering only requests whose host is `localhost`, a `.localhost`
/// subdomain, or a loopback IP address; any other host, including a page's own
/// domain rebound to the loopback interface, gets 403 Forbidden, and so does a
/// page of another origin that opens `/rpc`.
pub fn app(engine: Engine) -> Router {
    let rpc = get(rpc::connect).route_layer(middleware::from_fn(require_same_origin));
    Router::new()
        .route("/rpc", rpc)
        .with_state(engine)
        .fallback(web::handler)
        .layer(middleware::from_fn(require_loopback_host))
}

/// Serves [`app`] of `engine` on `listener` until `shutdown` completes. Open
/// sockets outlive it and close once the engine shuts down.
///
/// # Errors
///
/// The I/O error that ends the server.
pub async fn serve(
    listener: TcpListener,
    engine: Engine,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> io::Result<()> {
    axum::serve(listener, app(engine))
        .with_graceful_shutdown(shutdown)
        .await
}
