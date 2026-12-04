//! `ReqwestTransport` against real HTTP servers on the loopback interface.

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use futures::StreamExt;
use lemma_engine::adapter::{HttpTransport, ReqwestTransport};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use crate::common::serve;

fn key(headers: &HeaderMap) -> String {
    headers.get("x-api-key").and_then(|value| value.to_str().ok()).unwrap_or_default().to_owned()
}

async fn server() -> String {
    let router = Router::new()
        .route(
            "/stream",
            post(|headers: HeaderMap, body: String| async move {
                match key(&headers).as_str() {
                    "key" => (StatusCode::OK, format!("data: {body}\n\n")),
                    _ => (StatusCode::UNAUTHORIZED, "missing key".to_owned()),
                }
            }),
        )
        .route("/models", get(|headers: HeaderMap| async move { axum::Json(json!({ "key": key(&headers) })) }))
        .route("/page", get(|headers: HeaderMap| async move { format!("<p>{}</p>", key(&headers)) }));
    serve(router).await.unwrap()
}

fn credentials() -> Vec<(String, String)> {
    vec![("x-api-key".to_owned(), "key".to_owned())]
}

#[tokio::test]
async fn a_post_streams_the_body_of_a_success_and_fails_with_the_status_otherwise() {
    let base = server().await;
    let transport = ReqwestTransport::new();

    let mut stream =
        transport.post_stream(format!("{base}/stream"), credentials(), json!({ "model": "m" })).await.unwrap();
    let mut body = Vec::new();
    while let Some(chunk) = stream.next().await {
        body.extend(chunk.unwrap());
    }
    let rejected = transport.post_stream(format!("{base}/stream"), Vec::new(), json!({})).await;

    assert_eq!(String::from_utf8(body).unwrap(), "data: {\"model\":\"m\"}\n\n", "echoed request");
    assert_eq!(rejected.err().map(|e| e.message), Some("upstream 401: missing key".to_owned()), "rejected request");
}

#[tokio::test]
async fn gets_return_json_or_text_bodies() {
    let base = server().await;
    let transport = ReqwestTransport::new();

    let listing = transport.get_json(format!("{base}/models"), credentials()).await.unwrap();
    let page = transport.get_text(format!("{base}/page"), credentials()).await.unwrap();
    let not_json = transport.get_json(format!("{base}/page"), Vec::new()).await.unwrap_err();

    assert_eq!(listing, json!({ "key": "key" }), "JSON body");
    assert_eq!(page, "<p>key</p>", "text body");
    assert!(not_json.message.starts_with("transport: "), "{not_json}");
}

#[tokio::test]
async fn broken_connections_fail_as_transport_errors() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await?;
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n{}") {
            let mut chunk = [0; 1024];
            let read = socket.read(&mut chunk).await?;
            if read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..read]);
        }
        socket.write_all(b"HTTP/1.1 500 Internal Server Error\r\ncontent-length: 64\r\n\r\npartial").await?;
        socket.shutdown().await
    });
    let transport = ReqwestTransport::new();

    let cut_off = transport.post_stream(format!("http://{address}/stream"), Vec::new(), json!({})).await.err().unwrap();
    server.await.unwrap().unwrap();
    let unreachable =
        transport.post_stream(format!("http://{address}/stream"), Vec::new(), json!({})).await.err().unwrap();

    assert!(cut_off.message.starts_with("transport: error decoding response body"), "{cut_off}");
    assert!(unreachable.message.starts_with("transport: "), "{unreachable}");
}
