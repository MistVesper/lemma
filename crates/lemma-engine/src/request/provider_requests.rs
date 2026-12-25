use lemma_core::Failure;
use lemma_core::wire::{
    CheckProviderRequest, CreateProviderRequest, ListProvidersReply, Model, NewModelsRequest,
    Provider, SetWebProviderOrderRequest, UpdateProviderRequest, UpdateWebProviderRequest,
    WebFunction as WireWebFunction, WebProvider,
};
use lemma_provider::{CreateProviderInput, UpdateProviderInput, UpdateWebInput, WebFunction};

use crate::projection;
use crate::request::model_rows;
use crate::request::request_failure::{from_provider, parse_id};

use super::RequestHandler;

impl RequestHandler {
    pub(super) async fn list_providers(&self) -> ListProvidersReply {
        let providers = self.providers.list().await;
        ListProvidersReply {
            providers: providers.into_iter().map(projection::provider).collect(),
            capability_catalog: projection::capability_catalog(),
            param_catalog: projection::param_catalog(),
        }
    }

    pub(super) async fn create_provider(
        &self,
        request: CreateProviderRequest,
    ) -> Result<Provider, Failure> {
        let input = CreateProviderInput {
            api_format: request.api_format,
            identifier: request.identifier,
            name: request.name,
            base_url: request.base_url,
            api_key: request.api_key,
            api_path: request.api_path,
            models_path: request.models_path,
            models: model_rows::into_stored(request.models),
        };
        let created = self.providers.create(input).await;
        created.map(projection::provider).map_err(from_provider)
    }

    pub(super) async fn update_provider(
        &self,
        request: UpdateProviderRequest,
    ) -> Result<Provider, Failure> {
        let id = parse_id(&request.id)?;
        let input = UpdateProviderInput {
            api_format: request.api_format,
            name: request.name,
            base_url: request.base_url,
            api_key: request.api_key,
            api_path: request.api_path,
            models_path: request.models_path,
            enabled: request.enabled,
            models: request.models.map(model_rows::into_stored),
        };
        let updated = self.providers.update(id, input).await;
        updated.map(projection::provider).map_err(from_provider)
    }

    pub(super) async fn reset_provider(&self, id: &str) -> Result<Provider, Failure> {
        let reset = self.providers.reset(parse_id(id)?).await;
        reset.map(projection::provider).map_err(from_provider)
    }

    pub(super) async fn delete_provider(&self, id: &str) -> Result<(), Failure> {
        let deleted = self.providers.delete(parse_id(id)?).await;
        deleted.map_err(from_provider)
    }

    pub(super) async fn fetch_models(&self, id: &str) -> Result<Vec<String>, Failure> {
        let fetched = self.providers.fetch_models(parse_id(id)?).await;
        fetched.map_err(from_provider)
    }

    pub(super) async fn new_models(&self, request: &NewModelsRequest) -> Vec<Model> {
        let models = self
            .providers
            .new_models(request.api_format, &request.base_url, &request.ids)
            .await;
        models.into_iter().map(projection::model).collect()
    }

    pub(super) async fn check_provider(
        &self,
        request: &CheckProviderRequest,
    ) -> Result<(), Failure> {
        let id = parse_id(&request.id)?;
        let checked = self.providers.check(id, &request.model).await;
        checked.map_err(from_provider)
    }

    pub(super) async fn list_web_providers(&self) -> Vec<WebProvider> {
        let providers = self.providers.list_web().await;
        providers
            .into_iter()
            .map(projection::web_provider)
            .collect()
    }

    pub(super) async fn update_web_provider(
        &self,
        request: UpdateWebProviderRequest,
    ) -> Result<WebProvider, Failure> {
        let id = parse_id(&request.id)?;
        let input = UpdateWebInput {
            api_key: request.api_key,
            enabled: request.enabled,
        };
        let updated = self.providers.update_web(id, input).await;
        updated.map(projection::web_provider).map_err(from_provider)
    }

    pub(super) async fn set_web_provider_order(
        &self,
        request: &SetWebProviderOrderRequest,
    ) -> Result<Vec<WebProvider>, Failure> {
        let function = match request.function {
            WireWebFunction::Search => WebFunction::Search,
            WireWebFunction::Fetch => WebFunction::Fetch,
        };
        let ids: Vec<_> = request
            .ids
            .iter()
            .map(|id| parse_id(id))
            .collect::<Result<_, _>>()?;
        let providers = self.providers.set_web_order(function, &ids).await;
        let providers = providers.map_err(from_provider)?;
        Ok(providers
            .into_iter()
            .map(projection::web_provider)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::sync::Arc;
    use std::{env, fs};

    use bytes::Bytes;
    use lemma_ai::LlmClient;
    use lemma_core::wire::{NewModelsRequest, Reply, Request};
    use lemma_core::{ApiFormat, Failure, FailureReason};
    use lemma_http::{BoxResponse, ByteStream, FakeTransport, HttpTransport, TransportError};
    use lemma_provider::ProviderService;
    use lemma_session::SessionService;
    use lemma_workspace::{EnvironmentService, WorkspaceService};
    use serde_json::{Value, json};
    use uuid::Uuid;

    use crate::agent::{Agent, ConnectionId};

    use super::RequestHandler;

    /// Serves a model registry that lists `claude-a` and nothing else.
    #[derive(Debug)]
    struct OneListedModel;

    impl FakeTransport for OneListedModel {
        fn post_stream(
            &self,
            _url: String,
            _headers: Vec<(String, String)>,
            _body: Bytes,
        ) -> BoxResponse<'_, ByteStream> {
            Box::pin(async { Err(offline()) })
        }

        fn get_json(
            &self,
            _url: String,
            _headers: Vec<(String, String)>,
        ) -> BoxResponse<'_, Value> {
            Box::pin(async { Err(offline()) })
        }

        fn get_bytes(
            &self,
            _url: String,
            _headers: Vec<(String, String)>,
            _max_bytes: usize,
        ) -> BoxResponse<'_, Bytes> {
            let registry = json!({ "anthropic": { "models": { "claude-a": {
                "limit": { "context": 123_456 },
                "api": { "messages": { "base_url": "https://api.anthropic.com/v1" } },
            } } } });
            Box::pin(async move { Ok(Bytes::from(registry.to_string())) })
        }
    }

    fn offline() -> TransportError {
        TransportError::Classified(Failure::new(
            FailureReason::ProviderUnreachable,
            "offline".to_owned(),
        ))
    }

    #[tokio::test]
    async fn new_models_carry_the_published_window_and_the_format_defaults()
    -> Result<(), Box<dyn Error>> {
        let dir = env::temp_dir().join(format!("lemma-new-models-{}", Uuid::new_v4()));
        let transport = HttpTransport::fake(OneListedModel);
        let client = LlmClient::new(transport.clone());
        let providers = Arc::new(ProviderService::open(&dir, client, transport.clone())?);
        let environment = Arc::new(EnvironmentService::open(&dir)?);
        let sessions = SessionService::open(&dir).await?;
        let agent = Arc::new(Agent::new(
            sessions,
            WorkspaceService::open(&dir).await?,
            Arc::clone(&providers),
            Arc::clone(&environment),
            transport,
        ));
        let handler = RequestHandler::new(providers, environment, agent, ConnectionId::ENGINE);

        let reply = handler
            .call(Request::NewModels(NewModelsRequest {
                api_format: ApiFormat::AnthropicMessages,
                base_url: "https://api.anthropic.com".to_owned(),
                ids: vec!["claude-a".to_owned(), "claude-b".to_owned()],
            }))
            .await;
        let _ = fs::remove_dir_all(&dir);

        let Ok(Reply::NewModels(models)) = reply else {
            panic!("{reply:?}");
        };
        let rows: Vec<_> = models
            .iter()
            .map(|model| (model.id.as_str(), model.enabled, model.context_window))
            .collect();
        assert_eq!(
            rows,
            [("claude-a", true, Some(123_456)), ("claude-b", true, None)],
            "one enabled model per id in request order"
        );
        assert!(models[0].capabilities.tools, "{:?}", models[0]);
        assert!(
            models[0].params.iter().any(|spec| spec.key == "max_tokens"),
            "{:?}",
            models[0]
        );
        Ok(())
    }
}
