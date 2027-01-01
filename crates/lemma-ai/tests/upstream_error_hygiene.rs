//! Upstream error details reaching an adapter hide the request's API key and
//! URL userinfo and stay within 8192 bytes.

mod common;

use std::error::Error;

use bytes::Bytes;
use futures::{StreamExt, stream};
use lemma_ai::{Endpoint, LlmClient, ModelError};
use lemma_core::{ApiFormat, Failure, FailureReason};
use lemma_http::{
    BoxResponse, ByteStream, FakeTransport, HttpTransport, Revalidated, TransportError,
};
use serde_json::Value;

use crate::common::{ask, connect};

const KEY: &str = "sk-live-1";
const BASE_URL: &str = "https://user:secret@api.example.com/v1";
const REFUSAL: &str = "transport: error sending request for url \
    (https://user:secret@api.example.com/v1/chat/completions): key sk-live-1 rejected";
const MASKED_REFUSAL: &str = "transport: error sending request for url \
    (https://***@api.example.com/v1/chat/completions): key *** rejected";
const ECHOED: &str = "Incorrect API key provided: sk-live-1 for \
    https://user:secret@api.example.com/v1/chat/completions";
const MASKED_ECHO: &str =
    "Incorrect API key provided: *** for https://***@api.example.com/v1/chat/completions";
const ERROR_PREFIX: &str = "upstream error: {\"error\":{\"message\":\"";

#[derive(Debug)]
struct FailingTransport {
    message: String,
    mid_stream: bool,
}

impl FakeTransport for FailingTransport {
    fn post_stream(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _body: Bytes,
    ) -> BoxResponse<'_, ByteStream> {
        Box::pin(async move {
            if self.mid_stream {
                let body: ByteStream = Box::pin(stream::iter(vec![Err(refusal(&self.message))]));
                return Ok(body);
            }
            Err(TransportError::Classified(refusal(&self.message)))
        })
    }

    fn get_json(&self, _url: String, _headers: Vec<(String, String)>) -> BoxResponse<'_, Value> {
        Box::pin(async move { Err(TransportError::Classified(refusal(&self.message))) })
    }

    fn get_bytes(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
    ) -> BoxResponse<'_, Bytes> {
        Box::pin(async move { Err(TransportError::Classified(refusal(&self.message))) })
    }

    fn get_revalidated(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
        _etag: Option<String>,
    ) -> BoxResponse<'_, Revalidated> {
        Box::pin(async move { Err(TransportError::Classified(refusal(&self.message))) })
    }
}

#[derive(Debug)]
struct BodyTransport {
    body: String,
}

impl FakeTransport for BodyTransport {
    fn post_stream(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _body: Bytes,
    ) -> BoxResponse<'_, ByteStream> {
        Box::pin(async move {
            let chunk = Bytes::from(self.body.clone());
            let body: ByteStream = Box::pin(stream::iter(vec![Ok(chunk)]));
            Ok(body)
        })
    }

    fn get_json(&self, _url: String, _headers: Vec<(String, String)>) -> BoxResponse<'_, Value> {
        Box::pin(async move { Err(TransportError::Classified(refusal("no model listing"))) })
    }

    fn get_bytes(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
    ) -> BoxResponse<'_, Bytes> {
        Box::pin(async move { Err(TransportError::Classified(refusal("no page"))) })
    }

    fn get_revalidated(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
        _etag: Option<String>,
    ) -> BoxResponse<'_, Revalidated> {
        Box::pin(async move { Err(TransportError::Classified(refusal("no document"))) })
    }
}

fn refusal(detail: &str) -> Failure {
    Failure::new(FailureReason::ProviderUnreachable, detail.to_owned())
}

fn endpoint() -> Endpoint {
    Endpoint {
        api_format: ApiFormat::OpenAiChatCompletions,
        base_url: BASE_URL.to_owned(),
        api_path: String::new(),
        api_key: KEY.to_owned(),
    }
}

fn failing(message: &str, mid_stream: bool) -> FailingTransport {
    FailingTransport {
        message: message.to_owned(),
        mid_stream,
    }
}

fn error_chunk(message: &str) -> String {
    format!("data: {{\"error\":{{\"message\":\"{message}\"}}}}\n\n")
}

fn stream_failure<T>(events: Vec<Result<T, ModelError>>) -> Result<ModelError, Box<dyn Error>> {
    events
        .into_iter()
        .find_map(Result::err)
        .ok_or_else(|| "the stream carried no failure".into())
}

#[tokio::test]
async fn a_refused_request_hides_the_key_and_the_url_userinfo() -> Result<(), Box<dyn Error>> {
    let adapter = connect(failing(REFUSAL, false), endpoint());

    let error = adapter
        .stream(ask())
        .await
        .err()
        .ok_or("the request succeeded")?;

    assert_eq!(error.failure.detail, MASKED_REFUSAL, "masked refusal");
    Ok(())
}

#[tokio::test]
async fn a_transport_failure_mid_stream_hides_the_key_and_the_url_userinfo()
-> Result<(), Box<dyn Error>> {
    let adapter = connect(failing(REFUSAL, true), endpoint());

    let events: Vec<Result<_, ModelError>> = adapter.stream(ask()).await?.collect().await;

    let failure = stream_failure(events)?;
    assert_eq!(
        failure.failure.detail, MASKED_REFUSAL,
        "masked stream failure"
    );
    Ok(())
}

#[tokio::test]
async fn a_failed_model_listing_hides_the_key_and_the_url_userinfo() -> Result<(), Box<dyn Error>> {
    let client = LlmClient::new(HttpTransport::fake(failing(REFUSAL, false)));

    let error = client
        .list_models(endpoint())
        .await
        .err()
        .ok_or("the listing succeeded")?;

    assert_eq!(
        error.failure.detail, MASKED_REFUSAL,
        "masked listing failure"
    );
    Ok(())
}

#[tokio::test]
async fn an_error_event_of_a_streamed_answer_hides_the_key_and_the_url_userinfo()
-> Result<(), Box<dyn Error>> {
    let transport = BodyTransport {
        body: error_chunk(ECHOED),
    };
    let adapter = connect(transport, endpoint());

    let events: Vec<Result<_, ModelError>> = adapter.stream(ask()).await?.collect().await;

    let failure = stream_failure(events)?;
    assert_eq!(
        failure.failure.detail,
        format!("{ERROR_PREFIX}{MASKED_ECHO}\"}}}}"),
        "masked in-stream error"
    );
    Ok(())
}

#[tokio::test]
async fn an_error_body_of_a_snapshot_answer_hides_the_key_and_the_url_userinfo()
-> Result<(), Box<dyn Error>> {
    let transport = BodyTransport {
        body: format!("{{\"error\":{{\"message\":\"{ECHOED}\"}}}}"),
    };
    let mut request = ask();
    request.wire.stream = Some(false);
    let adapter = connect(transport, endpoint());

    let error = adapter
        .stream(request)
        .await
        .err()
        .ok_or("the request succeeded")?;

    assert_eq!(
        error.failure.detail,
        format!("{ERROR_PREFIX}{MASKED_ECHO}\"}}}}"),
        "masked snapshot error"
    );
    Ok(())
}

#[tokio::test]
async fn an_oversized_error_message_ends_at_a_character_boundary() -> Result<(), Box<dyn Error>> {
    let transport = BodyTransport {
        body: error_chunk(&"€".repeat(4000)),
    };
    let adapter = connect(transport, endpoint());

    let events: Vec<Result<_, ModelError>> = adapter.stream(ask()).await?.collect().await;

    let detail = stream_failure(events)?.failure.detail;
    assert!(
        detail.starts_with(ERROR_PREFIX),
        "keeps the diagnostic prefix: {detail}"
    );
    assert!(
        detail.len() <= 8192 && detail.len() > 8189,
        "longest prefix within 8192 bytes: {}",
        detail.len()
    );
    assert!(
        detail[ERROR_PREFIX.len()..].chars().all(|c| c == '€'),
        "whole characters"
    );
    Ok(())
}
