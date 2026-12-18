//! `LoopbackServer` authentication, loopback host guard, Electron `app://lemma`
//! CORS preflight, server-streaming termination on shutdown, and `lemma.lock` release.

mod common;

use std::error::Error;
use std::time::Duration;

use common::DataDir;
use futures::StreamExt;
use lemma_engine::{EngineOpenError, LoopbackServer};
use reqwest::{Client, Method, StatusCode};
use serde_json::{Value, json};
use tokio::time;

const CREATE_SESSION: &str = "/lemma.v1.SessionService/CreateSession";
const DELETE_SESSION: &str = "/lemma.v1.SessionService/DeleteSession";
const LIST_SESSIONS: &str = "/lemma.v1.SessionService/ListSessions";
const WATCH_STATUSES: &str = "/lemma.v1.AgentService/WatchSessionStatuses";

#[tokio::test]
async fn loopback_server_enforces_bearer_auth_host_check_and_desktop_cors()
-> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    let server = LoopbackServer::start(&dir.0).await?;
    assert!(server.port() > 0, "bound non-zero port");
    assert_eq!(server.token().len(), 64, "256-bit hex bearer token");

    let url = format!("{}{LIST_SESSIONS}", server.base_url());
    let auth = format!("Bearer {}", server.token());
    let client = Client::new();

    let missing_auth = client
        .post(&url)
        .header("content-type", "application/json")
        .body("{}")
        .send()
        .await?;
    assert_eq!(missing_auth.status(), StatusCode::UNAUTHORIZED);

    let wrong_scheme = client
        .post(&url)
        .header("authorization", server.token())
        .header("content-type", "application/json")
        .body("{}")
        .send()
        .await?;
    assert_eq!(wrong_scheme.status(), StatusCode::UNAUTHORIZED);

    let wrong_len = client
        .post(&url)
        .header("authorization", "Bearer short")
        .header("content-type", "application/json")
        .body("{}")
        .send()
        .await?;
    assert_eq!(wrong_len.status(), StatusCode::UNAUTHORIZED);

    let wrong_token = format!("Bearer {}", "0".repeat(64));
    let mismatched = client
        .post(&url)
        .header("authorization", wrong_token)
        .header("content-type", "application/json")
        .body("{}")
        .send()
        .await?;
    assert_eq!(mismatched.status(), StatusCode::UNAUTHORIZED);

    let rebound_host = client
        .post(&url)
        .header("host", "evil.example")
        .header("authorization", &auth)
        .header("content-type", "application/json")
        .body("{}")
        .send()
        .await?;
    assert_eq!(rebound_host.status(), StatusCode::FORBIDDEN);

    let foreign_origin = client
        .post(&url)
        .header("origin", "https://evil.example")
        .header("authorization", &auth)
        .header("content-type", "application/json")
        .body("{}")
        .send()
        .await?;
    assert_eq!(foreign_origin.status(), StatusCode::FORBIDDEN);

    let preflight = client
        .request(Method::OPTIONS, &url)
        .header("origin", "app://lemma")
        .header("access-control-request-method", "POST")
        .header(
            "access-control-request-headers",
            "authorization, content-type, connect-protocol-version",
        )
        .send()
        .await?;
    assert_eq!(preflight.status(), StatusCode::NO_CONTENT);
    assert_eq!(
        preflight
            .headers()
            .get("access-control-allow-origin")
            .and_then(|v| v.to_str().ok()),
        Some("app://lemma"),
    );
    assert_eq!(
        preflight
            .headers()
            .get("access-control-allow-private-network")
            .and_then(|v| v.to_str().ok()),
        Some("true"),
    );

    let valid = client
        .post(&url)
        .header("origin", "app://lemma")
        .header("authorization", &auth)
        .header("content-type", "application/json")
        .body("{}")
        .send()
        .await?;
    assert_eq!(valid.status(), StatusCode::OK);
    assert_eq!(
        valid
            .headers()
            .get("access-control-allow-origin")
            .and_then(|v| v.to_str().ok()),
        Some("app://lemma"),
    );
    let payload: Value = valid.json().await?;
    assert_eq!(payload, json!({}));

    server.close().await;
    Ok(())
}

#[tokio::test]
async fn unauthorized_desktop_requests_answer_with_the_cors_headers() -> Result<(), Box<dyn Error>>
{
    let dir = DataDir::new();
    let server = LoopbackServer::start(&dir.0).await?;
    let url = format!("{}{LIST_SESSIONS}", server.base_url());
    let client = Client::new();

    for authorization in [None, Some(format!("Bearer {}", "0".repeat(64)))] {
        let mut request = client
            .post(&url)
            .header("origin", "app://lemma")
            .header("content-type", "application/json")
            .body("{}");
        if let Some(value) = &authorization {
            request = request.header("authorization", value);
        }
        let rejected = request.send().await?;
        assert_eq!(rejected.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(
            rejected
                .headers()
                .get("access-control-allow-origin")
                .and_then(|v| v.to_str().ok()),
            Some("app://lemma"),
            "a rejected bearer still answers the desktop origin"
        );
        assert_eq!(
            rejected
                .headers()
                .get("access-control-expose-headers")
                .and_then(|v| v.to_str().ok()),
            Some("connect-content-encoding, grpc-status, grpc-message")
        );
    }

    server.close().await;
    Ok(())
}

#[tokio::test]
async fn loopback_server_closes_open_streams_and_releases_data_dir_lock()
-> Result<(), Box<dyn Error>> {
    let dir = DataDir::new();
    let server = LoopbackServer::start(&dir.0).await?;

    let second = LoopbackServer::start(&dir.0).await;
    assert!(
        matches!(second, Err(EngineOpenError::DataDirLocked(_))),
        "second start while open must fail with DataDirLocked: {second:?}"
    );

    let client = Client::new();
    let auth = format!("Bearer {}", server.token());
    let mut envelope = vec![0_u8, 0, 0, 0, 2];
    envelope.extend_from_slice(b"{}");
    let resp = client
        .post(format!("{}{WATCH_STATUSES}", server.base_url()))
        .header("authorization", &auth)
        .header("content-type", "application/connect+json")
        .body(envelope)
        .send()
        .await?;
    assert_eq!(resp.status(), StatusCode::OK);

    let created: Value = client
        .post(format!("{}{CREATE_SESSION}", server.base_url()))
        .header("authorization", &auth)
        .header("content-type", "application/json")
        .body("{}")
        .send()
        .await?
        .json()
        .await?;
    let session_id = created["session"]["id"].as_str().ok_or("missing id")?;
    let deleted = client
        .post(format!("{}{DELETE_SESSION}", server.base_url()))
        .header("authorization", &auth)
        .header("content-type", "application/json")
        .body(json!({ "id": session_id }).to_string())
        .send()
        .await?;
    assert_eq!(deleted.status(), StatusCode::OK);

    let mut stream = resp.bytes_stream();
    let first_chunk = time::timeout(Duration::from_secs(5), stream.next())
        .await?
        .ok_or("expected status frame after DeleteSession")??;
    assert!(!first_chunk.is_empty(), "received Connect stream frame");

    time::timeout(Duration::from_secs(5), server.close()).await?;
    server.close().await;

    while let Some(item) = time::timeout(Duration::from_secs(5), stream.next()).await? {
        let _ = item?;
    }

    let reopened = LoopbackServer::start(&dir.0).await?;
    reopened.close().await;
    Ok(())
}
