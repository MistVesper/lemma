//! `ReqwestTransport` against a real HTTP server on the loopback interface.

use std::convert::Infallible;
use std::error::Error;
use std::future::pending;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use bytes::Bytes;
use futures::{StreamExt, stream};
use lemma_exec::adapter::{HttpTransport, ReqwestTransport};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn serve(router: Router) -> Result<String, Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move { axum::serve(listener, router).await });
    Ok(format!("http://{address}"))
}

async fn echo_stream(headers: HeaderMap, body: String) -> (StatusCode, String) {
    if headers.get("x-api-key").is_none_or(|key| key != "key") {
        return (StatusCode::UNAUTHORIZED, "missing key".to_owned());
    }
    (StatusCode::OK, format!("data: {body}\n\n"))
}

fn key() -> Vec<(String, String)> {
    vec![("x-api-key".to_owned(), "key".to_owned())]
}

#[tokio::test]
async fn a_post_streams_the_response_body_of_a_success() -> Result<(), Box<dyn Error>> {
    let base = serve(Router::new().route("/stream", post(echo_stream))).await?;

    let mut stream = ReqwestTransport::new()
        .post_stream(
            format!("{base}/stream"),
            key(),
            Bytes::from_static(br#"{"model":"m"}"#),
        )
        .await?;
    let mut body = Vec::new();
    while let Some(chunk) = stream.next().await {
        body.extend_from_slice(&chunk?);
    }

    assert_eq!(
        String::from_utf8(body)?,
        "data: {\"model\":\"m\"}\n\n",
        "streamed body, echoing the JSON request with its headers accepted"
    );
    Ok(())
}

#[tokio::test]
async fn a_stalled_post_stream_fails_after_the_idle_timeout() -> Result<(), Box<dyn Error>> {
    let router = Router::new().route(
        "/stall",
        post(|| async {
            let s = stream::once(async { Ok::<Bytes, Infallible>(Bytes::from_static(b"first")) })
                .chain(stream::once(async {
                    pending::<()>().await;
                    Ok::<Bytes, Infallible>(Bytes::new())
                }));
            Body::from_stream(s)
        }),
    );
    let base = serve(router).await?;

    let mut stream = ReqwestTransport::with_stream_idle_timeout(Duration::from_millis(80))
        .post_stream(
            format!("{base}/stall"),
            Vec::new(),
            Bytes::from_static(b"{}"),
        )
        .await?;
    let first = stream.next().await.ok_or("missing first chunk")??;
    assert_eq!(&first[..], b"first");
    let second = stream.next().await.ok_or("missing timeout error")?;
    let Err(err) = second else {
        return Err("stalled stream did not time out".into());
    };
    assert!(
        err.message.contains("stream idle timeout"),
        "expected idle timeout, got {err}"
    );
    Ok(())
}

#[tokio::test]
async fn a_post_whose_response_headers_never_arrive_fails_after_the_idle_timeout()
-> Result<(), Box<dyn Error>> {
    let base = serve(Router::new().route("/silent", post(pending::<()>))).await?;

    let result = ReqwestTransport::with_stream_idle_timeout(Duration::from_millis(80))
        .post_stream(
            format!("{base}/silent"),
            Vec::new(),
            Bytes::from_static(b"{}"),
        )
        .await;

    let Err(error) = result else {
        return Err("a silent upstream streamed".into());
    };
    assert!(
        error.message.contains("stream idle timeout"),
        "expected idle timeout, got {error}"
    );
    Ok(())
}

#[tokio::test]
async fn an_error_status_fails_with_the_status_and_body() -> Result<(), Box<dyn Error>> {
    let base = serve(Router::new().route("/stream", post(echo_stream))).await?;

    let result = ReqwestTransport::new()
        .post_stream(
            format!("{base}/stream"),
            Vec::new(),
            Bytes::from_static(b"{}"),
        )
        .await;

    let Err(error) = result else {
        return Err("a rejected request streamed".into());
    };
    assert_eq!(error.message, "upstream 401: missing key", "error");
    Ok(())
}

#[tokio::test]
async fn an_error_body_cut_off_midway_fails_as_a_transport_error() -> Result<(), Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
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
        socket
            .write_all(b"HTTP/1.1 500 Internal Server Error\r\ncontent-length: 64\r\n\r\npartial")
            .await?;
        socket.shutdown().await
    });

    let result = ReqwestTransport::new()
        .post_stream(
            format!("http://{address}/stream"),
            Vec::new(),
            Bytes::from_static(b"{}"),
        )
        .await;

    let Err(error) = result else {
        return Err("a cut-off error body streamed".into());
    };
    assert!(
        error
            .message
            .starts_with("transport: error decoding response body"),
        "{error}"
    );
    server.await??;
    Ok(())
}

#[tokio::test]
async fn an_error_body_is_read_up_to_64_kib() -> Result<(), Box<dyn Error>> {
    let base = serve(Router::new().route(
        "/stream",
        post(|| async { (StatusCode::INTERNAL_SERVER_ERROR, "x".repeat(256 * 1024)) }),
    ))
    .await?;

    let result = ReqwestTransport::new()
        .post_stream(
            format!("{base}/stream"),
            Vec::new(),
            Bytes::from_static(b"{}"),
        )
        .await;

    let Err(error) = result else {
        return Err("a rejected request streamed".into());
    };
    assert_eq!(
        error.message,
        format!("upstream 500: {}", "x".repeat(64 * 1024)),
        "error"
    );
    Ok(())
}

#[tokio::test]
async fn a_get_returns_the_json_body() -> Result<(), Box<dyn Error>> {
    let router = Router::new().route(
        "/models",
        get(|headers: HeaderMap| async move {
            let key = headers
                .get("x-api-key")
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_owned();
            axum::Json(json!({ "key": key }))
        }),
    );
    let base = serve(router).await?;

    let body: Value = ReqwestTransport::new()
        .get_json(format!("{base}/models"), key())
        .await?;

    assert_eq!(body, json!({ "key": "key" }), "body");
    Ok(())
}

#[tokio::test]
async fn a_get_bytes_returns_bounded_bodies_and_rejects_oversized_responses()
-> Result<(), Box<dyn Error>> {
    let router = Router::new().route(
        "/page",
        get(|headers: HeaderMap| async move {
            let key = headers
                .get("x-api-key")
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default()
                .to_owned();
            format!("<p>{key}</p>")
        }),
    );
    let base = serve(router).await?;

    let body = ReqwestTransport::new()
        .get_bytes(format!("{base}/page"), key(), 1024)
        .await?;
    assert_eq!(&body[..], b"<p>key</p>");

    let too_large = ReqwestTransport::new()
        .get_bytes(format!("{base}/page"), key(), 4)
        .await;
    let Err(err) = too_large else {
        return Err("oversized response was not rejected".into());
    };
    assert!(err.message.contains("exceeds 4-byte limit"), "{err}");
    Ok(())
}

#[tokio::test]
async fn a_get_of_a_body_that_is_not_json_fails() -> Result<(), Box<dyn Error>> {
    let base = serve(Router::new().route("/models", get(|| async { "<html>" }))).await?;

    let result = ReqwestTransport::new()
        .get_json(format!("{base}/models"), Vec::new())
        .await;

    let Err(error) = result else {
        return Err("an HTML body parsed as JSON".into());
    };
    assert!(error.message.starts_with("transport: "), "{error}");
    Ok(())
}

#[tokio::test]
async fn an_unreachable_server_fails_as_a_transport_error() -> Result<(), Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    drop(listener);

    let result = ReqwestTransport::new()
        .post_stream(
            format!("http://{address}/stream"),
            Vec::new(),
            Bytes::from_static(b"{}"),
        )
        .await;

    let Err(error) = result else {
        return Err("a closed port accepted the request".into());
    };
    assert!(error.message.starts_with("transport: "), "{error}");
    Ok(())
}

#[tokio::test]
async fn truncated_post_stream_and_oversized_chunked_get_bytes_fail() -> Result<(), Box<dyn Error>>
{
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    tokio::spawn(async move {
        if let Ok((mut sock, _)) = listener.accept().await {
            let mut req_buf = [0_u8; 512];
            let _ = sock.read(&mut req_buf).await;
            let _ = sock
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nshort")
                .await;
        }
    });
    let mut stream = ReqwestTransport::new()
        .post_stream(
            format!("http://{addr}/cut"),
            Vec::new(),
            Bytes::from_static(b"{}"),
        )
        .await?;
    let mut saw_err = None;
    while let Some(item) = stream.next().await {
        if let Err(err) = item {
            saw_err = Some(err);
            break;
        }
    }
    assert!(
        saw_err.is_some_and(|e| e.message.starts_with("transport: ")),
        "truncated stream reported as transport error"
    );

    let chunked_router = Router::new().route(
        "/chunked",
        get(|| async {
            Body::from_stream(stream::iter([
                Ok::<_, Infallible>(Bytes::from_static(b"1234")),
                Ok(Bytes::from_static(b"5678")),
            ]))
        }),
    );
    let base = serve(chunked_router).await?;
    let oversized = ReqwestTransport::new()
        .get_bytes(format!("{base}/chunked"), Vec::new(), 5)
        .await;
    assert!(
        oversized
            .err()
            .is_some_and(|e| e.message.contains("exceeds 5-byte limit")),
        "chunked body past max_bytes rejected"
    );
    Ok(())
}
