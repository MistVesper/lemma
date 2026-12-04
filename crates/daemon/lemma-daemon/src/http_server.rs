use std::io;

use axum::Router;
use axum::body::Body;
use axum::http::{Response, StatusCode, Uri, header};
use tokio::net::TcpListener;

use crate::web_dist::WebDist;

/// Wraps `api` with the web build as fallback.
pub fn app(api: Router) -> Router {
    api.fallback(web_build)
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
    axum::serve(listener, app(api)).with_graceful_shutdown(shutdown).await
}

async fn web_build(uri: Uri) -> Response<Body> {
    let path = uri.path().trim_start_matches('/');
    web_file(if path.is_empty() { "index.html" } else { path })
}

fn web_file(path: &str) -> Response<Body> {
    use axum::response::IntoResponse;

    match WebDist::get(path) {
        Some(file) => {
            let cache = if path.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
            let headers = [(header::CONTENT_TYPE, file.metadata.mimetype()), (header::CACHE_CONTROL, cache)];
            (headers, Body::from(file.data)).into_response()
        }
        None if !path.contains('.') => web_file("index.html"),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
