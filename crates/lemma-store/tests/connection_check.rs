//! Connectivity check outcomes against scripted upstream answers.

use std::env;
use std::error::Error;
use std::fs;
use std::future;
use std::io;
use std::path::PathBuf;
use std::time::Duration;

use futures::{StreamExt, stream};

use lemma_core::{
    Adapter, ApiFormat, BoxEventStream, Connector, ContextWindowRegistry, Endpoint, Failure,
    FailureReason, ModelCapabilities, ModelError, ModelRequest,
};
use lemma_core::{StopReason, StreamEvent};
use lemma_store::provider::{CreateProviderInput, ProviderError, ProviderModel, ProviderService};
use tokio::time::{self, Instant};
use uuid::Uuid;

struct ScriptedAdapter;

impl Adapter for ScriptedAdapter {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let events = match req.model.as_str() {
            "answers" => vec![
                Ok(StreamEvent::TextStart),
                Ok(StreamEvent::TextDelta {
                    delta: "pong".to_owned(),
                }),
            ],
            "errors-in-stream" => vec![Err(ModelError::new(Failure::new(
                FailureReason::ProviderFailure,
                "model overloaded".to_owned(),
            )))],
            "closes-early" => Vec::new(),
            "opens-then-closes" => vec![Ok(StreamEvent::TextStart)],
            "thinks" => vec![
                Ok(StreamEvent::ThinkingStart),
                Ok(StreamEvent::ThinkingDelta {
                    delta: "hmm".to_owned(),
                }),
            ],
            "finishes-empty" => vec![Ok(StreamEvent::Done {
                stop_reason: StopReason::Stop,
                usage: None,
            })],
            "never-connects" => return future::pending().await,
            "connects-slowly-and-never-answers" => {
                time::sleep(Duration::from_secs(6)).await;
                let opened = stream::iter([Ok(StreamEvent::TextStart)]);
                return Ok(Box::pin(opened.chain(stream::pending())));
            }
            _ => {
                return Err(ModelError::new(Failure::new(
                    FailureReason::ModelNotFound,
                    "HTTP 404: model not found".to_owned(),
                )));
            }
        };
        Ok(Box::pin(stream::iter(events)))
    }
}

struct ScriptedConnector;

impl Connector for ScriptedConnector {
    type Adapter = ScriptedAdapter;

    fn connect(&self, _endpoint: Endpoint) -> ScriptedAdapter {
        ScriptedAdapter
    }

    async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
        Ok(vec![])
    }

    async fn fetch_context_windows(&self) -> Result<ContextWindowRegistry, ModelError> {
        Err(ModelError::new(Failure::new(
            FailureReason::ProviderUnreachable,
            "models.dev unreachable".to_owned(),
        )))
    }
}

const LISTED_MODELS: [&str; 9] = [
    "answers",
    "errors-in-stream",
    "closes-early",
    "opens-then-closes",
    "thinks",
    "finishes-empty",
    "never-connects",
    "connects-slowly-and-never-answers",
    "missing",
];

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> io::Result<Self> {
        let dir = env::temp_dir().join(format!("lemma-connection-check-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn listed_model(id: &str) -> ProviderModel {
    ProviderModel {
        id: id.to_owned(),
        name: id.to_owned(),
        enabled: true,
        context_window: 128_000,
        vendor: String::new(),
        release_date: String::new(),
        capabilities: ModelCapabilities::default(),
        params: Vec::new(),
    }
}

async fn check(model: &str) -> Result<(), ProviderError> {
    let Ok(dir) = TempDir::new() else {
        unreachable!("temporary data directory");
    };
    let service = ProviderService::open(&dir.0, ScriptedConnector)?;
    let created = service
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: "main".to_owned(),
            name: "Main".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: LISTED_MODELS.iter().copied().map(listed_model).collect(),
        })
        .await?;
    service.check(created.id, model).await
}

async fn check_failure(model: &str) -> Failure {
    match check(model).await {
        Err(ProviderError::Check(classified)) => classified,
        other => panic!("expected a check failure for {model}, got {other:?}"),
    }
}

#[tokio::test]
async fn a_model_that_starts_answering_passes() {
    assert!(
        check("answers").await.is_ok(),
        "answering model should pass"
    );
}

#[tokio::test]
async fn a_model_that_finishes_without_text_passes() {
    assert!(
        check("finishes-empty").await.is_ok(),
        "empty completion should pass"
    );
}

#[tokio::test]
async fn a_model_that_starts_thinking_passes() {
    assert!(
        check("thinks").await.is_ok(),
        "a thinking delta proves the connection before any text arrives"
    );
}

#[tokio::test]
async fn a_stream_that_opens_a_block_without_answering_breaks_the_stream_contract() {
    assert_eq!(
        check_failure("opens-then-closes").await,
        Failure::new(
            FailureReason::Internal,
            "connection check: the adapter stream ended without a reply or an error".to_owned()
        ),
        "a stream without a content delta or completion breaks the adapter contract"
    );
}

#[tokio::test]
async fn a_rejected_request_fails_with_the_upstream_classification() {
    assert_eq!(
        check_failure("missing").await,
        Failure::new(
            FailureReason::ModelNotFound,
            "HTTP 404: model not found".to_owned()
        ),
        "rejected model failure"
    );
}

#[tokio::test]
async fn a_stream_error_fails_with_its_classification() {
    assert_eq!(
        check_failure("errors-in-stream").await,
        Failure::new(
            FailureReason::ProviderFailure,
            "model overloaded".to_owned()
        ),
        "stream error failure"
    );
}

#[tokio::test]
async fn a_stream_that_closes_before_answering_breaks_the_stream_contract() {
    assert_eq!(
        check_failure("closes-early").await,
        Failure::new(
            FailureReason::Internal,
            "connection check: the adapter stream ended without a reply or an error".to_owned()
        ),
        "a stream that ends without any event breaks the adapter contract"
    );
}

#[tokio::test]
async fn a_blank_model_fails_before_connecting() -> Result<(), Box<dyn Error>> {
    let result = check("   ").await;
    assert!(
        matches!(result, Err(ProviderError::ModelRequired)),
        "blank model must require model: {result:?}"
    );
    Ok(())
}

#[tokio::test]
async fn a_model_the_provider_does_not_list_fails_before_connecting() -> Result<(), Box<dyn Error>>
{
    let result = check("unlisted").await;
    assert!(
        matches!(result, Err(ProviderError::ModelNotFound)),
        "an unlisted model must not be checked: {result:?}"
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_model_that_stays_silent_times_out_after_ten_seconds() {
    for model in ["never-connects", "connects-slowly-and-never-answers"] {
        let started = Instant::now();

        assert_eq!(
            check_failure(model).await,
            Failure::new(
                FailureReason::ProviderTimeout,
                "connection check: no answer within 10s".to_owned()
            ),
            "failure of {model}"
        );
        assert_eq!(
            started.elapsed(),
            Duration::from_secs(10),
            "the limit covers connecting and reading together for {model}"
        );
    }
}
