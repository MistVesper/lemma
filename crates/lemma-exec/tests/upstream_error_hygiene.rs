//! Upstream error details reaching an adapter hide the request's API key and
//! URL userinfo and stay within 8192 bytes.

mod common;

use std::error::Error;

use bytes::Bytes;
use futures::{StreamExt, stream};
use lemma_core::{Adapter, ApiFormat, Connector, Endpoint, ModelError, failure};
use lemma_exec::adapter::{ByteStream, HttpConnector, HttpTransport, TransportError};
use lemma_proto::lemma::v1::unavailable;
use serde_json::Value;

use crate::common::ask;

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

#[derive(Clone)]
struct FailingTransport {
    message: String,
    mid_stream: bool,
}

impl HttpTransport for FailingTransport {
    async fn post_stream(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _body: Bytes,
    ) -> Result<ByteStream, TransportError> {
        if self.mid_stream {
            return Ok(Box::pin(stream::iter(vec![Err(refusal(&self.message))])));
        }
        Err(TransportError::Classified(refusal(&self.message)))
    }

    async fn get_json(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
    ) -> Result<Value, TransportError> {
        Err(TransportError::Classified(refusal(&self.message)))
    }

    async fn get_bytes(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
    ) -> Result<Bytes, TransportError> {
        Err(TransportError::Classified(refusal(&self.message)))
    }
}

#[derive(Clone)]
struct BodyTransport {
    body: String,
}

impl HttpTransport for BodyTransport {
    async fn post_stream(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _body: Bytes,
    ) -> Result<ByteStream, TransportError> {
        let body = Bytes::from(self.body.clone());
        Ok(Box::pin(stream::iter(vec![Ok(body)])))
    }

    async fn get_json(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
    ) -> Result<Value, TransportError> {
        Err(TransportError::Classified(refusal("no model listing")))
    }

    async fn get_bytes(
        &self,
        _url: String,
        _headers: Vec<(String, String)>,
        _max_bytes: usize,
    ) -> Result<Bytes, TransportError> {
        Err(TransportError::Classified(refusal("no page")))
    }
}

fn refusal(detail: &str) -> ModelError {
    ModelError::new(failure::unavailable(
        unavailable::Reason::ProviderUnreachable,
        detail.to_owned(),
    ))
}

fn endpoint() -> Endpoint {
    Endpoint {
        api_format: ApiFormat::OpenAiCompatible,
        base_url: BASE_URL.to_owned(),
        api_path: String::new(),
        models_path: String::new(),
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
    let adapter = HttpConnector::new(failing(REFUSAL, false)).connect(endpoint());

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
    let adapter = HttpConnector::new(failing(REFUSAL, true)).connect(endpoint());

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
    let connector = HttpConnector::new(failing(REFUSAL, false));

    let error = connector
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
    let adapter = HttpConnector::new(transport).connect(endpoint());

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
    let adapter = HttpConnector::new(transport).connect(endpoint());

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
    let adapter = HttpConnector::new(transport).connect(endpoint());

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
