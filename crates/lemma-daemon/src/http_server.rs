use std::io;

use axum::{Router, middleware};
use lemma_engine::require_loopback_host;
use tokio::net::TcpListener;

use crate::web;

/// Wraps `api` with the web build as fallback, answering only requests whose
/// host is `localhost`, a `.localhost` subdomain, or a loopback IP address;
/// any other host, including a page's own domain rebound to the loopback
/// interface, gets 403 Forbidden.
pub fn app(api: Router) -> Router {
    api.fallback(web::handler)
        .layer(middleware::from_fn(require_loopback_host))
}

/// Serves [`app`] of `api` on `listener` until `shutdown` completes.
///
/// # Errors
///
/// The I/O error that ends the server.
pub async fn serve(
    listener: TcpListener,
    api: Router,
    shutdown: impl Future<Output = ()> + Send + 'static,
) -> io::Result<()> {
    axum::serve(listener, app(api))
        .with_graceful_shutdown(shutdown)
        .await
}
