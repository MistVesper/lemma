use std::convert::Infallible;
use std::error::Error;
use std::future::pending;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::routing::{get, post};
use bytes::Bytes;
use futures::{StreamExt, stream};
use lemma_core::FailureReason;
use tokio::net::TcpListener;

use super::{ReqwestTransport, TransportError};

const SHORT: Duration = Duration::from_millis(80);
const LONG: Duration = Duration::from_secs(10);

async fn serve(router: Router) -> Result<String, Box<dyn Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let address = listener.local_addr()?;
    tokio::spawn(async move { axum::serve(listener, router).await });
    Ok(format!("http://{address}"))
}

#[tokio::test]
async fn a_stalled_post_stream_fails_after_the_idle_timeout() -> Result<(), Box<dyn Error>> {
    let router = Router::new().route(
        "/stall",
        post(|| async {
            let first = stream::iter([Ok::<_, Infallible>(Bytes::from_static(b"first"))]);
            Body::from_stream(first.chain(stream::pending()))
        }),
    );
    let base = serve(router).await?;

    let mut stream = ReqwestTransport::with_timeouts(SHORT, LONG)?
        .post_stream(
            format!("{base}/stall"),
            Vec::new(),
            Bytes::from_static(b"{}"),
        )
        .await?;
    let first = stream.next().await.ok_or("missing first chunk")?;
    let first = first.map_err(|failure| failure.detail)?;
    assert_eq!(&first[..], b"first");
    let second = stream.next().await.ok_or("missing timeout error")?;

    assert!(
        matches!(
            &second,
            Err(failure) if failure.reason == FailureReason::ProviderTimeout
                && failure.detail.contains("stream idle timeout")
        ),
        "{second:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_post_whose_response_headers_never_arrive_fails_after_the_idle_timeout()
-> Result<(), Box<dyn Error>> {
    let base = serve(Router::new().route("/silent", post(pending::<()>))).await?;

    let failed = ReqwestTransport::with_timeouts(SHORT, LONG)?
        .post_stream(
            format!("{base}/silent"),
            Vec::new(),
            Bytes::from_static(b"{}"),
        )
        .await
        .err();

    assert!(
        matches!(
            &failed,
            Some(TransportError::Classified(failure))
                if failure.reason == FailureReason::ProviderTimeout
                    && failure.detail.contains("stream idle timeout")
        ),
        "{failed:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_get_whose_answer_never_arrives_fails_as_a_provider_timeout() -> Result<(), Box<dyn Error>>
{
    let base = serve(Router::new().route("/models", get(pending::<()>))).await?;

    let answer = ReqwestTransport::with_timeouts(LONG, SHORT)?
        .get_json(format!("{base}/models"), Vec::new())
        .await;

    assert!(
        matches!(
            &answer,
            Err(TransportError::Classified(failure))
                if failure.reason == FailureReason::ProviderTimeout
        ),
        "{answer:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_get_whose_body_stalls_fails_as_a_provider_timeout() -> Result<(), Box<dyn Error>> {
    let router = Router::new().route(
        "/models",
        get(|| async {
            let first = stream::iter([Ok::<_, Infallible>(Bytes::from_static(b"{"))]);
            Body::from_stream(first.chain(stream::pending()))
        }),
    );
    let url = format!("{}/models", serve(router).await?);
    let transport = ReqwestTransport::with_timeouts(LONG, Duration::from_millis(500))?;

    let (json, bytes) = tokio::join!(
        transport.get_json(url.clone(), Vec::new()),
        transport.get_bytes(url.clone(), Vec::new(), 1024),
    );

    for error in [json.err(), bytes.err()] {
        assert!(
            matches!(
                &error,
                Some(TransportError::Classified(failure))
                    if failure.reason == FailureReason::ProviderTimeout
                        && failure.detail.contains("read response body: ")
            ),
            "{error:?}"
        );
    }
    Ok(())
}
