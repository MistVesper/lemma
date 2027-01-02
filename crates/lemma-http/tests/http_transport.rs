//! `HttpTransport` against a real HTTP server on the loopback interface.

use std::convert::Infallible;
use std::error::Error;
use std::io::Write;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, StatusCode, header};
use axum::routing::{get, post};
use bytes::Bytes;
use flate2::Compression;
use flate2::write::GzEncoder;
use futures::{StreamExt, stream};
use lemma_core::{Failure, FailureReason};
use lemma_http::{HttpTransport, Revalidated, TransportError, collect_bytes};
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

async fn serve(router: Router) -> Result<String, Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move { axum::serve(listener, router).await });
    Ok(format!("http://{address}"))
}

/// The failure a transport classified itself, or the status it left to the API format.
fn classified(error: TransportError) -> Result<Failure, Box<dyn Error>> {
    match error {
        TransportError::Classified(failure) => Ok(failure),
        TransportError::Status { status, body } => {
            Err(format!("unexpected status {status}: {body}").into())
        }
    }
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

    let mut stream = HttpTransport::new()?
        .post_stream(
            format!("{base}/stream"),
            key(),
            Bytes::from_static(br#"{"model":"m"}"#),
        )
        .await?;
    let mut body = Vec::new();
    while let Some(chunk) = stream.next().await {
        body.extend_from_slice(&chunk.map_err(|failure| failure.detail)?);
    }

    assert_eq!(
        String::from_utf8(body)?,
        "data: {\"model\":\"m\"}\n\n",
        "streamed body, echoing the JSON request with its headers accepted"
    );
    Ok(())
}

#[tokio::test]
async fn an_error_status_fails_with_the_status_and_body() -> Result<(), Box<dyn Error>> {
    let base = serve(Router::new().route("/stream", post(echo_stream))).await?;

    let result = HttpTransport::new()?
        .post_stream(
            format!("{base}/stream"),
            Vec::new(),
            Bytes::from_static(b"{}"),
        )
        .await;

    let Err(error) = result else {
        return Err("a rejected request streamed".into());
    };
    assert_eq!(error.to_string(), "upstream 401: missing key", "error");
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

    let result = HttpTransport::new()?
        .post_stream(
            format!("http://{address}/stream"),
            Vec::new(),
            Bytes::from_static(b"{}"),
        )
        .await;

    let Err(error) = result else {
        return Err("a cut-off error body streamed".into());
    };
    let error = classified(error)?;
    assert_eq!(
        error.reason,
        FailureReason::ReplyInterrupted,
        "interrupted body classification"
    );
    assert!(
        error.detail.starts_with("read response body: "),
        "{}",
        error.detail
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

    let result = HttpTransport::new()?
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
        error.to_string(),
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

    let body: Value = HttpTransport::new()?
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

    let body = HttpTransport::new()?
        .get_bytes(format!("{base}/page"), key(), 1024)
        .await?;
    assert_eq!(&body[..], b"<p>key</p>");

    let too_large = HttpTransport::new()?
        .get_bytes(format!("{base}/page"), key(), 4)
        .await;
    let Err(err) = too_large else {
        return Err("oversized response was not rejected".into());
    };
    let err = classified(err)?;
    assert!(
        err.detail.contains("exceeds 4-byte limit"),
        "{}",
        err.detail
    );
    Ok(())
}

#[tokio::test]
async fn a_get_of_a_body_that_is_not_json_fails() -> Result<(), Box<dyn Error>> {
    let base = serve(Router::new().route("/models", get(|| async { "<html>" }))).await?;

    let result = HttpTransport::new()?
        .get_json(format!("{base}/models"), Vec::new())
        .await;

    let Err(error) = result else {
        return Err("an HTML body parsed as JSON".into());
    };
    let error = classified(error)?;
    assert_eq!(
        error.reason,
        FailureReason::EndpointMismatch,
        "unparsable body classification"
    );
    assert!(error.detail.starts_with("bad json: "), "{}", error.detail);
    Ok(())
}

#[tokio::test]
async fn a_get_whose_json_body_is_cut_off_fails_as_an_interrupted_reply()
-> Result<(), Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await?;
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            let mut chunk = [0; 1024];
            let read = socket.read(&mut chunk).await?;
            if read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..read]);
        }
        socket
            .write_all(b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 64\r\n\r\n{\"data\"")
            .await?;
        socket.shutdown().await
    });

    let result = HttpTransport::new()?
        .get_json(format!("http://{address}/models"), Vec::new())
        .await;

    let Err(error) = result else {
        return Err("a cut-off body parsed".into());
    };
    let error = classified(error)?;
    assert_eq!(
        error.reason,
        FailureReason::ReplyInterrupted,
        "cut-off GET body classification"
    );
    assert!(
        error.detail.starts_with("read response body: "),
        "{}",
        error.detail
    );
    server.await??;
    Ok(())
}

#[tokio::test]
async fn an_unreachable_server_fails_as_a_transport_error() -> Result<(), Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    drop(listener);

    let result = HttpTransport::new()?
        .post_stream(
            format!("http://{address}/stream"),
            Vec::new(),
            Bytes::from_static(b"{}"),
        )
        .await;

    let Err(error) = result else {
        return Err("a closed port accepted the request".into());
    };
    let error = classified(error)?;
    assert_eq!(
        error.reason,
        FailureReason::ProviderUnreachable,
        "unreachable classification"
    );
    assert!(error.detail.starts_with("transport: "), "{}", error.detail);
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
    let mut stream = HttpTransport::new()?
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
        saw_err.is_some_and(|e| e.reason == FailureReason::ReplyInterrupted
            && e.detail.starts_with("read response body: ")),
        "truncated stream reported as an interrupted reply"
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
    let oversized = HttpTransport::new()?
        .get_bytes(format!("{base}/chunked"), Vec::new(), 5)
        .await;
    assert!(
        oversized
            .err()
            .and_then(|e| classified(e).ok())
            .is_some_and(|e| e.detail.contains("exceeds 5-byte limit")),
        "chunked body past max_bytes rejected"
    );
    Ok(())
}

#[tokio::test]
async fn a_gzip_body_is_decoded_and_limited_by_its_decoded_size() -> Result<(), Box<dyn Error>> {
    let text = "registry ".repeat(1000);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(text.as_bytes())?;
    let encoded = Bytes::from(encoder.finish()?);
    let limit = encoded.len();
    assert!(limit < text.len(), "the fixture compresses");
    let router = Router::new().route(
        "/registry",
        get(move |headers: HeaderMap| async move {
            let accepts_gzip = headers
                .get(header::ACCEPT_ENCODING)
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| value.contains("gzip"));
            if accepts_gzip {
                Ok(([(header::CONTENT_ENCODING, "gzip")], encoded))
            } else {
                Err(StatusCode::NOT_ACCEPTABLE)
            }
        }),
    );
    let url = format!("{}/registry", serve(router).await?);
    let transport = HttpTransport::new()?;

    let body = transport
        .get_bytes(url.clone(), Vec::new(), text.len())
        .await?;
    let over_limit = transport.get_bytes(url, Vec::new(), limit).await;

    assert_eq!(body, text.as_bytes(), "decoded body");
    let Err(error) = over_limit else {
        return Err("a body whose decoded size exceeds the limit was accepted".into());
    };
    let detail = classified(error)?.detail;
    assert!(
        detail.contains(&format!("exceeds {limit}-byte limit")),
        "{detail}"
    );
    Ok(())
}

#[tokio::test]
async fn a_post_stream_asks_for_an_uncompressed_body() -> Result<(), Box<dyn Error>> {
    let router = Router::new().route(
        "/stream",
        post(|headers: HeaderMap| async move {
            let accepted = headers.get_all(header::ACCEPT_ENCODING).iter();
            accepted
                .map(|value| String::from_utf8_lossy(value.as_bytes()))
                .collect::<Vec<_>>()
                .join(", ")
        }),
    );
    let base = serve(router).await?;

    for headers in [
        Vec::new(),
        vec![("Accept-Encoding".to_owned(), "gzip".to_owned())],
    ] {
        let stream = HttpTransport::new()?
            .post_stream(
                format!("{base}/stream"),
                headers.clone(),
                Bytes::from_static(b"{}"),
            )
            .await?;
        let accepted = collect_bytes(stream)
            .await
            .map_err(|failure| failure.detail)?;

        assert_eq!(
            accepted, b"identity",
            "the only Accept-Encoding value with caller headers {headers:?}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn a_revalidated_get_returns_the_body_only_when_its_entity_tag_changed()
-> Result<(), Box<dyn Error>> {
    const CURRENT: &str = "W/\"2\"";
    let router = Router::new()
        .route(
            "/tagged",
            get(|headers: HeaderMap| async move {
                let known = headers.get(header::IF_NONE_MATCH);
                if known.is_some_and(|etag| etag == CURRENT) {
                    Err(StatusCode::NOT_MODIFIED)
                } else {
                    Ok(([(header::ETAG, CURRENT)], "body"))
                }
            }),
        )
        .route(
            "/untagged",
            get(|headers: HeaderMap| async move {
                headers.contains_key(header::IF_NONE_MATCH).to_string()
            }),
        );
    let base = serve(router).await?;
    let transport = HttpTransport::new()?;
    let fetch = |path: &str, max_bytes: usize, etag: Option<&str>| {
        let (url, etag) = (format!("{base}/{path}"), etag.map(str::to_owned));
        transport.get_revalidated(url, Vec::new(), max_bytes, etag)
    };
    let modified = |body: &'static str, etag: Option<&str>| Revalidated::Modified {
        body: Bytes::from_static(body.as_bytes()),
        etag: etag.map(str::to_owned),
    };

    let current = modified("body", Some(CURRENT));
    assert_eq!(fetch("tagged", 4, None).await?, current);
    assert_eq!(fetch("tagged", 4, Some("W/\"1\"")).await?, current);
    assert_eq!(
        fetch("tagged", 4, Some(CURRENT)).await?,
        Revalidated::NotModified
    );
    assert_eq!(
        fetch("untagged", 5, None).await?,
        modified("false", None),
        "without an entity tag the request is unconditional"
    );
    let Err(error) = fetch("tagged", 3, None).await else {
        return Err("an oversized body was accepted".into());
    };
    let detail = classified(error)?.detail;
    assert!(detail.contains("exceeds 3-byte limit"), "{detail}");
    let Err(error) = fetch("missing", 4, Some(CURRENT)).await else {
        return Err("a missing document was accepted".into());
    };
    assert_eq!(error.to_string(), "upstream 404: ");
    Ok(())
}
