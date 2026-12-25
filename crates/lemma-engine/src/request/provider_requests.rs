use lemma_core::wire::{
    CheckProviderRequest, CreateProviderRequest, ListProvidersReply, Model, NewModelsRequest,
    Provider, SetWebProviderOrderRequest, UpdateProviderRequest, UpdateWebProviderRequest,
    WebFunction as WireWebFunction, WebProvider,
};
use lemma_core::{Connector, Failure};
use lemma_store::provider::{
    CreateProviderInput, UpdateProviderInput, UpdateWebInput, WebFunction,
};

use crate::projection;
use crate::request::model_rows;
use crate::request::request_failure::{from_provider, parse_id};

use super::RequestHandler;

impl<C: Connector> RequestHandler<C> {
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
        let (models, out_of_range) = model_rows::into_stored(request.models);
        let input = CreateProviderInput {
            api_format: request.api_format,
            identifier: request.identifier,
            name: request.name,
            base_url: request.base_url,
            api_key: request.api_key,
            api_path: request.api_path,
            models_path: request.models_path,
            models,
        };
        let created = self.providers.create(input).await;
        created
            .map(projection::provider)
            .map_err(|e| from_provider(model_rows::mark_out_of_range(e, &out_of_range)))
    }

    pub(super) async fn update_provider(
        &self,
        request: UpdateProviderRequest,
    ) -> Result<Provider, Failure> {
        let id = parse_id(&request.id)?;
        let (models, out_of_range) = request.models.map(model_rows::into_stored).unzip();
        let input = UpdateProviderInput {
            api_format: request.api_format,
            name: request.name,
            base_url: request.base_url,
            api_key: request.api_key,
            api_path: request.api_path,
            models_path: request.models_path,
            enabled: request.enabled,
            models,
        };
        let out_of_range = out_of_range.unwrap_or_default();
        let updated = self.providers.update(id, input).await;
        updated
            .map(projection::provider)
            .map_err(|e| from_provider(model_rows::mark_out_of_range(e, &out_of_range)))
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
    use std::collections::BTreeMap;
    use std::error::Error;
    use std::sync::Arc;
    use std::{env, fs};

    use lemma_core::wire::{NewModelsRequest, Reply, Request};
    use lemma_core::{
        Adapter, ApiFormat, BoxEventStream, Connector, Endpoint, Failure, FailureReason,
        ModelError, ModelRegistry, ModelRequest, RegistryModel, RegistryProvider,
    };
    use lemma_exec::adapter::ReqwestTransport;
    use lemma_store::environment::EnvironmentService;
    use lemma_store::provider::ProviderService;
    use lemma_store::session::SessionService;
    use uuid::Uuid;

    use super::RequestHandler;
    use crate::agent::{Agent, ConnectionId};

    fn offline() -> ModelError {
        ModelError::new(Failure::new(
            FailureReason::ProviderUnreachable,
            "offline".to_owned(),
        ))
    }

    #[derive(Debug)]
    struct Offline;

    impl Adapter for Offline {
        async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
            Err(offline())
        }
    }

    #[derive(Debug)]
    struct OneListedModel;

    impl Connector for OneListedModel {
        type Adapter = Offline;

        fn connect(&self, _endpoint: Endpoint) -> Offline {
            Offline
        }

        async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
            Err(offline())
        }

        async fn fetch_model_registry(&self) -> Result<ModelRegistry, ModelError> {
            let published = RegistryModel {
                context_window: Some(123_456),
                ..RegistryModel::default()
            };
            Ok(ModelRegistry {
                providers: vec![RegistryProvider {
                    api_urls: vec!["https://api.anthropic.com/v1".to_owned()],
                    models: BTreeMap::from([("claude-a".to_owned(), published)]),
                }],
            })
        }
    }

    #[tokio::test]
    async fn new_models_carry_the_published_window_and_the_format_defaults()
    -> Result<(), Box<dyn Error>> {
        let dir = env::temp_dir().join(format!("lemma-new-models-{}", Uuid::new_v4()));
        let providers = Arc::new(ProviderService::open(&dir, OneListedModel)?);
        let environment = Arc::new(EnvironmentService::open(&dir)?);
        let sessions = SessionService::open(&dir).await?;
        let agent = Arc::new(Agent::new(
            sessions,
            Arc::clone(&providers),
            Arc::clone(&environment),
            ReqwestTransport::new()?,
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
            [("claude-a", true, 123_456), ("claude-b", true, 1_000_000)],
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
