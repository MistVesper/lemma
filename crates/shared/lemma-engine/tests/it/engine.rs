use std::error::Error;
use std::fs;
use std::io;

use axum::Router;
use axum::body::{Body, Bytes};
use axum::http::{Method, Request};
use axum::routing::get;
use futures::stream;
use lemma_engine::{Engine, EngineRequestError, ResponseHead, db};
use serde_json::Value;
use sqlx::SqlitePool;
use sqlx::sqlite::SqliteConnectOptions;

use crate::common::DataDir;

const LIST_SESSIONS: &str = "/lemma.v1.SessionService/ListSessions";

fn json_header() -> (String, String) {
    ("content-type".to_owned(), "application/json".to_owned())
}

async fn post(engine: &Engine, path: &str) -> Result<ResponseHead, EngineRequestError> {
    engine.request("POST", path, &[json_header()], b"{}".to_vec()).await
}

#[tokio::test]
async fn open_names_the_startup_step_that_failed() -> Result<(), Box<dyn Error>> {
    let [unparsable, file, unwritable, undatabased, unmigratable] = [(); 5].map(|()| DataDir::new());
    fs::create_dir_all(&unparsable.0)?;
    fs::write(unparsable.0.join("secrets.json"), "not json")?;
    fs::write(&file.0, "")?;
    fs::create_dir_all(unwritable.0.join("secrets.json"))?;
    fs::create_dir_all(undatabased.0.join("lemma.db"))?;
    Engine::open(&unmigratable.0).await?.close().await;
    let options = SqliteConnectOptions::new().filename(unmigratable.0.join("lemma.db"));
    let database = SqlitePool::connect_with(options).await?;
    sqlx::query("UPDATE _sqlx_migrations SET checksum = X'00'").execute(&database).await?;
    database.close().await;
    let cases = [
        (&unparsable, "secrets.json: ".to_owned()),
        (&file, format!("create {}: ", file.0.display())),
        (&unwritable, format!("write {}: ", unwritable.0.join("secrets.json").display())),
        (&undatabased, "open lemma.db: ".to_owned()),
        (&unmigratable, "migrate lemma.db: ".to_owned()),
    ];

    for (dir, prefix) in cases {
        let error = Engine::open(&dir.0).await.err().ok_or("the engine opened")?;
        assert!(error.to_string().starts_with(&prefix), "{error} starts with {prefix}");
    }
    assert_eq!(fs::read_to_string(unparsable.0.join("secrets.json"))?, "not json", "an unparsable file is kept");
    Ok(())
}

#[tokio::test]
async fn requests_open_bodies_until_read_to_the_end_or_cancelled() -> Result<(), Box<dyn Error>> {
    use tower::ServiceExt;

    let dir = DataDir::new();
    let engine = Engine::open(&dir.0).await?;

    let created = post(&engine, "/lemma.v1.SessionService/CreateSession").await?;
    let mut bytes = Vec::new();
    while let Some(chunk) = engine.read(created.body).await? {
        bytes.extend(chunk);
    }
    let session: Value = serde_json::from_slice(&bytes)?;
    let cancelled = post(&engine, LIST_SESSIONS).await?;
    engine.cancel(cancelled.body);
    let invalid = engine.request("NOT A METHOD", LIST_SESSIONS, &[], Vec::new()).await.err().map(|e| e.to_string());
    let method = Method::from_bytes(b"NOT A METHOD").err().ok_or("the method parses")?;
    let request = Request::post(LIST_SESSIONS).header("content-type", "application/json").body(Body::from("{}"))?;
    let routed = engine.router().oneshot(request).await?;

    assert_eq!(created.status, 200, "{created:?}");
    assert!(created.headers.contains(&json_header()), "{created:?}");
    assert!(session["session"]["id"].is_string(), "{session}");
    for closed in [created.body, cancelled.body, 99_999] {
        let read = engine.read(closed).await.map_err(|e| e.to_string());
        assert_eq!(read, Err(format!("no open response body {closed}")), "body {closed}");
    }
    assert_eq!(invalid, Some(format!("invalid request: {method}")), "an invalid method");
    assert_eq!(routed.status().as_u16(), 200, "the router serves the engine's services");
    engine.close().await;
    engine.close().await;
    assert_eq!(post(&engine, LIST_SESSIONS).await?.status, 500, "a closed engine fails requests");
    Ok(())
}

#[tokio::test]
async fn a_failing_body_reports_its_error_and_closes() -> Result<(), Box<dyn Error>> {
    let failing = || async {
        Body::from_stream(stream::iter([Ok(Bytes::from_static(b"first")), Err(io::Error::other("connection reset"))]))
    };
    let engine = Engine::new(Router::new().route("/", get(failing)), db::in_memory().await?);

    let head = engine.request("GET", "/", &[], Vec::new()).await?;
    let mut reads = Vec::new();
    for _ in 0..3 {
        reads.push(engine.read(head.body).await.map_err(|e| e.to_string()));
    }

    let closed = format!("no open response body {}", head.body);
    assert_eq!(reads, [Ok(Some(b"first".to_vec())), Err("response body: connection reset".to_owned()), Err(closed)]);
    Ok(())
}
