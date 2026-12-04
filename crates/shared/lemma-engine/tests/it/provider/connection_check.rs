//! Connectivity check outcomes against scripted upstream answers.

use std::error::Error;

use futures::stream;
use lemma_engine::db;
use lemma_engine::model::{
    Adapter, ApiFormat, BoxEventStream, Connector, Endpoint, ModelError, ModelRequest, StopReason, StreamEvent,
};
use lemma_engine::provider::{CreateCustomInput, ProviderService};

struct ScriptedAdapter;

impl Adapter for ScriptedAdapter {
    async fn stream(&self, req: ModelRequest) -> Result<BoxEventStream, ModelError> {
        let events = match req.model.as_str() {
            "answers" => vec![Ok(StreamEvent::TextStart), Ok(StreamEvent::TextDelta { delta: "pong".to_owned() })],
            "errors-in-stream" => vec![Err(ModelError::new("model overloaded".to_owned()))],
            "closes-early" => Vec::new(),
            "finishes-empty" => vec![Ok(StreamEvent::Done { stop_reason: StopReason::Stop, usage: None })],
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
        Ok(Vec::new())
    }
}

#[tokio::test]
async fn a_check_passes_once_the_model_answers_and_reports_why_it_did_not() -> Result<(), Box<dyn Error>> {
    let service = ProviderService::new(db::in_memory().await?, "test-secret-key", ScriptedConnector);
    let created = service
        .create_custom(CreateCustomInput {
            api_format: ApiFormat::OpenAiCompatible,
            identifier: "main".to_owned(),
            name: "Main".to_owned(),
            base_url: "https://api.example.com/v1".to_owned(),
            api_key: "sk-test".to_owned(),
            api_path: String::new(),
            models_path: String::new(),
            models: Vec::new(),
        })
        .await?;

    for (model, expected) in [
        ("answers", Ok(())),
        ("finishes-empty", Ok(())),
        ("missing", Err("check: HTTP 404: model not found")),
        ("errors-in-stream", Err("check: model overloaded")),
        ("closes-early", Err("check: stream ended without a response")),
        ("   ", Err("model required")),
    ] {
        let checked = service.check(created.id, model).await.map_err(|e| e.to_string());
        assert_eq!(checked, expected.map_err(str::to_owned), "{model:?}");
    }
    Ok(())
}
