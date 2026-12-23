//! The HTTP application over a temporary engine and the web build in
//! `web/dist`, addressed to a loopback host unless a test says otherwise.

mod common;

use std::error::Error;
use std::fs;
use std::path::Path;

use axum::body::{Body, to_bytes};
use axum::http::{HeaderName, Request, Response, StatusCode, header};
use common::open_engine;
use tower::ServiceExt;

const LOOPBACK_HOST: &str = "127.0.0.1:1025";

async fn send(request: Request<Body>) -> Result<Response<Body>, Box<dyn Error>> {
    let (_dir, engine) = open_engine().await?;
    let response = lemma_daemon::app(engine.clone()).oneshot(request).await?;
    engine.close().await;
    Ok(response)
}

async fn get_from(host: &str, uri: &str) -> Result<Response<Body>, Box<dyn Error>> {
    send(
        Request::get(uri)
            .header(header::HOST, host)
            .body(Body::empty())?,
    )
    .await
}

async fn get(uri: &str) -> Result<Response<Body>, Box<dyn Error>> {
    get_from(LOOPBACK_HOST, uri).await
}

fn header_of(response: &Response<Body>, name: HeaderName) -> Option<&str> {
    response
        .headers()
        .get(name)
        .and_then(|value| value.to_str().ok())
}

#[tokio::test]
async fn the_root_serves_the_index_without_caching() -> Result<(), Box<dyn Error>> {
    let response = get("/").await?;

    assert_eq!(response.status(), StatusCode::OK, "status");
    assert_eq!(
        header_of(&response, header::CACHE_CONTROL),
        Some("no-cache"),
        "cache-control"
    );
    assert!(
        header_of(&response, header::CONTENT_TYPE).is_some_and(|t| t.starts_with("text/html")),
        "{:?}",
        response.headers()
    );
    Ok(())
}

#[tokio::test]
async fn hashed_assets_are_cached_as_immutable() -> Result<(), Box<dyn Error>> {
    let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/dist/assets");
    let asset = fs::read_dir(assets)?
        .next()
        .ok_or("web/dist/assets is empty")??
        .file_name();
    let asset = asset.to_str().ok_or("the asset name is not UTF-8")?;

    let response = get(&format!("/assets/{asset}")).await?;

    assert_eq!(response.status(), StatusCode::OK, "status");
    assert_eq!(
        header_of(&response, header::CACHE_CONTROL),
        Some("public, max-age=31536000, immutable"),
        "cache-control"
    );
    Ok(())
}

#[tokio::test]
async fn a_client_route_falls_back_to_the_index() -> Result<(), Box<dyn Error>> {
    let index = to_bytes(get("/").await?.into_body(), usize::MAX).await?;

    let route = get("/sessions/42").await?;

    assert_eq!(route.status(), StatusCode::OK, "status");
    assert_eq!(
        to_bytes(route.into_body(), usize::MAX).await?,
        index,
        "body"
    );
    Ok(())
}

#[tokio::test]
async fn a_missing_file_is_not_found() -> Result<(), Box<dyn Error>> {
    let response = get("/missing.png").await?;

    assert_eq!(response.status(), StatusCode::NOT_FOUND, "status");
    Ok(())
}

#[tokio::test]
async fn a_plain_request_to_the_socket_path_is_a_bad_request() -> Result<(), Box<dyn Error>> {
    let response = get("/rpc").await?;

    assert_eq!(response.status(), StatusCode::BAD_REQUEST, "status");
    Ok(())
}

#[tokio::test]
async fn requests_addressed_to_a_loopback_host_are_served() -> Result<(), Box<dyn Error>> {
    for host in [
        "localhost:5173",
        "LOCALHOST",
        "app.localhost:1025",
        "127.0.0.1",
        "127.8.9.1:1025",
        "[::1]:1025",
    ] {
        let response = get_from(host, "/").await?;

        assert_eq!(response.status(), StatusCode::OK, "{host}");
    }
    let absolute = get_from("evil.example:1025", "http://localhost:1025/").await?;
    assert_eq!(
        absolute.status(),
        StatusCode::OK,
        "an absolute-form target names the host"
    );
    Ok(())
}

#[tokio::test]
async fn requests_addressed_to_any_other_host_are_forbidden() -> Result<(), Box<dyn Error>> {
    for path in ["/", "/rpc", "/missing.png"] {
        for host in [
            "evil.example:1025",
            "localhost.evil.example",
            "localhost.",
            "192.168.1.2:1025",
            "[::ffff:127.0.0.1]:1025",
            "",
        ] {
            let response = get_from(host, path).await?;

            assert_eq!(
                response.status(),
                StatusCode::FORBIDDEN,
                "{path} for {host:?}"
            );
        }
        let hostless = send(Request::get(path).body(Body::empty())?).await?;
        assert_eq!(
            hostless.status(),
            StatusCode::FORBIDDEN,
            "{path} without a host"
        );
    }
    Ok(())
}
