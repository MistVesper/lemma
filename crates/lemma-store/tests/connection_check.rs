//! Connectivity check outcomes against scripted upstream answers.

use std::error::Error;

use futures::stream;

use lemma_core::{
    Adapter, ApiFormat, BoxEventStream, Connector, ContextWindowRegistry, Endpoint, ModelError,
    ModelRequest,
};
use lemma_core::{StopReason, StreamEvent};
use lemma_store::db;
use lemma_store::provider::{CreateProviderInput, ProviderError, ProviderModel, ProviderService};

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
            "errors-in-stream" => vec![Err(ModelError::new("model overloaded".to_owned()))],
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
            _ => return Err(ModelError::new("HTTP 404: model not found".to_owned())),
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
        Err(ModelError::new("models.dev unreachable".to_owned()))
    }
}

const LISTED_MODELS: [&str; 7] = [
    "answers",
    "errors-in-stream",
    "closes-early",
    "opens-then-closes",
    "thinks",
    "finishes-empty",
    "missing",
];

async fn check(model: &str) -> Result<(), ProviderError> {
    let Ok(db) = db::in_memory().await else {
        unreachable!("in-memory sqlite migration");
    };
    let service = ProviderService::new(db, "test-secret-key", ScriptedConnector);
    let created = service
        .create(CreateProviderInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: "main".to_owned(),
            name: "Main".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: LISTED_MODELS
                .iter()
                .map(|id| ProviderModel::new(id, ApiFormat::OpenAiCompatible, 128_000))
                .collect(),
        })
        .await?;
    service.check(created.id, model).await
}

async fn check_failure(model: &str) -> String {
    match check(model).await {
        Err(ProviderError::Check(message)) => message,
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
async fn a_model_that_only_thinks_passes() {
    assert!(
        check("thinks").await.is_ok(),
        "a thinking delta counts as answering"
    );
}

#[tokio::test]
async fn a_stream_that_opens_a_block_without_answering_fails() {
    assert_eq!(
        check_failure("opens-then-closes").await,
        "stream ended without a response",
        "a stream without a content delta or completion fails"
    );
}

#[tokio::test]
async fn a_rejected_request_fails_with_the_upstream_message() {
    assert_eq!(
        check_failure("missing").await,
        "HTTP 404: model not found",
        "rejected model error message"
    );
}

#[tokio::test]
async fn a_stream_error_fails_with_its_message() {
    assert_eq!(
        check_failure("errors-in-stream").await,
        "model overloaded",
        "stream error message"
    );
}

#[tokio::test]
async fn a_stream_that_closes_before_answering_fails() {
    assert_eq!(
        check_failure("closes-early").await,
        "stream ended without a response",
        "early stream close message"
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
