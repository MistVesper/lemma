#![deny(clippy::wildcard_enum_match_arm)]

use std::sync::Arc;

use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use lemma_core::Connector;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::{
    CheckProviderRequest, CheckProviderResponse, CreateProviderRequest, CreateProviderResponse,
    DeleteProviderRequest, DeleteProviderResponse, FetchModelsRequest, FetchModelsResponse,
    ListProvidersRequest, ListProvidersResponse, ListWebProvidersRequest, ListWebProvidersResponse,
    NewModelsRequest, NewModelsResponse, ResetProviderRequest, ResetProviderResponse,
    SetWebProviderOrderRequest, SetWebProviderOrderResponse, UpdateProviderRequest,
    UpdateProviderResponse, UpdateWebProviderRequest, UpdateWebProviderResponse,
};
use lemma_store::provider::{
    CreateProviderInput, ProviderService, UpdateProviderInput, UpdateWebInput, WebFunction,
    WebProviderKind, WebProviderView,
};

use crate::rpc::connect_error;
use crate::rpc::parse_id::parse_id;
use crate::rpc::provider_failure::map_domain;
use crate::rpc::provider_mapping::{
    capability_catalog_to_proto, models_from_proto, models_to_proto, param_catalog_to_proto,
    require_format, to_proto,
};
use crate::rpc::service_stub;

#[derive(Debug)]
pub(crate) struct ProviderRpc<C> {
    domain: Arc<ProviderService<C>>,
}

impl<C: Connector> ProviderRpc<C> {
    #[must_use]
    pub(crate) fn new(domain: Arc<ProviderService<C>>) -> Self {
        Self { domain }
    }
}

#[allow(refining_impl_trait)]
impl<C: Connector> service_stub::ProviderService for ProviderRpc<C> {
    async fn list_providers(
        &self,
        _ctx: RequestContext,
        _request: ServiceRequest<'_, ListProvidersRequest>,
    ) -> ServiceResult<ListProvidersResponse> {
        let providers = self.domain.list().await.map_err(map_domain)?;
        Response::ok(ListProvidersResponse {
            providers: providers.into_iter().map(to_proto).collect(),
            capability_catalog: capability_catalog_to_proto(),
            param_catalog: param_catalog_to_proto(),
            ..Default::default()
        })
    }

    async fn create_provider(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, CreateProviderRequest>,
    ) -> ServiceResult<CreateProviderResponse> {
        let api_format = require_format(request.api_format.as_known())?;
        let input = CreateProviderInput {
            api_format,
            identifier: request.identifier.to_string(),
            name: request.name.to_string(),
            base_url: request.base_url.to_string(),
            api_key: request.api_key.to_string(),
            api_path: request.api_path.to_string(),
            models_path: request.models_path.to_string(),
            models: models_from_proto(request.models.iter())?,
        };
        let provider = self.domain.create(input).await.map_err(map_domain)?;
        Response::ok(CreateProviderResponse {
            provider: to_proto(provider).into(),
            ..Default::default()
        })
    }

    async fn update_provider(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, UpdateProviderRequest>,
    ) -> ServiceResult<UpdateProviderResponse> {
        let id = parse_id(request.id)?;
        let models = match request.models.as_option() {
            Some(patch) => Some(models_from_proto(patch.models.iter())?),
            None => None,
        };
        let input = UpdateProviderInput {
            name: request.name.map(ToString::to_string),
            base_url: request.base_url.map(ToString::to_string),
            api_key: request.api_key.map(ToString::to_string),
            api_path: request.api_path.map(ToString::to_string),
            models_path: request.models_path.map(ToString::to_string),
            enabled: request.enabled,
            models,
        };
        let provider = self.domain.update(id, input).await.map_err(map_domain)?;
        Response::ok(UpdateProviderResponse {
            provider: to_proto(provider).into(),
            ..Default::default()
        })
    }

    async fn reset_provider(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, ResetProviderRequest>,
    ) -> ServiceResult<ResetProviderResponse> {
        let provider = self
            .domain
            .reset(parse_id(request.id)?)
            .await
            .map_err(map_domain)?;
        Response::ok(ResetProviderResponse {
            provider: to_proto(provider).into(),
            ..Default::default()
        })
    }

    async fn delete_provider(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, DeleteProviderRequest>,
    ) -> ServiceResult<DeleteProviderResponse> {
        self.domain
            .delete(parse_id(request.id)?)
            .await
            .map_err(map_domain)?;
        Response::ok(DeleteProviderResponse::default())
    }

    async fn fetch_models(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, FetchModelsRequest>,
    ) -> ServiceResult<FetchModelsResponse> {
        let models = self
            .domain
            .fetch_models(parse_id(request.id)?)
            .await
            .map_err(map_domain)?;
        Response::ok(FetchModelsResponse {
            models,
            ..Default::default()
        })
    }

    async fn new_models(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, NewModelsRequest>,
    ) -> ServiceResult<NewModelsResponse> {
        let api_format = require_format(request.api_format.as_known())?;
        let ids: Vec<String> = request.ids.iter().map(ToString::to_string).collect();
        let models = self
            .domain
            .new_models(api_format, request.base_url, &ids)
            .await;
        Response::ok(NewModelsResponse {
            models: models_to_proto(models),
            ..Default::default()
        })
    }

    async fn check_provider(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, CheckProviderRequest>,
    ) -> ServiceResult<CheckProviderResponse> {
        let id = parse_id(request.id)?;
        self.domain
            .check(id, request.model)
            .await
            .map_err(map_domain)?;
        Response::ok(CheckProviderResponse::default())
    }

    async fn list_web_providers(
        &self,
        _ctx: RequestContext,
        _request: ServiceRequest<'_, ListWebProvidersRequest>,
    ) -> ServiceResult<ListWebProvidersResponse> {
        let providers = self.domain.list_web().await.map_err(map_domain)?;
        Response::ok(ListWebProvidersResponse {
            providers: providers.into_iter().map(web_to_proto).collect(),
            ..Default::default()
        })
    }

    async fn update_web_provider(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, UpdateWebProviderRequest>,
    ) -> ServiceResult<UpdateWebProviderResponse> {
        let input = UpdateWebInput {
            api_key: request.api_key.map(ToString::to_string),
            enabled: request.enabled,
        };
        let provider = self
            .domain
            .update_web(parse_id(request.id)?, input)
            .await
            .map_err(map_domain)?;
        Response::ok(UpdateWebProviderResponse {
            provider: web_to_proto(provider).into(),
            ..Default::default()
        })
    }

    async fn set_web_provider_order(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, SetWebProviderOrderRequest>,
    ) -> ServiceResult<SetWebProviderOrderResponse> {
        let function = web_function_from_proto(request.function.as_known())?;
        let ids: Vec<_> = request
            .ids
            .iter()
            .map(|id| parse_id(id))
            .collect::<Result<_, _>>()?;
        let providers = self
            .domain
            .set_web_order(function, &ids)
            .await
            .map_err(map_domain)?;
        Response::ok(SetWebProviderOrderResponse {
            providers: providers.into_iter().map(web_to_proto).collect(),
            ..Default::default()
        })
    }
}

fn web_to_proto(view: WebProviderView) -> v1::WebProvider {
    let kind = match view.kind {
        WebProviderKind::Native => v1::web_provider::Kind::Native,
        WebProviderKind::Exa => v1::web_provider::Kind::Exa,
        WebProviderKind::DeepSeek => v1::web_provider::Kind::Deepseek,
    };
    v1::WebProvider {
        id: view.id.to_string(),
        kind: kind.into(),
        name: view.name,
        enabled: view.enabled,
        api_key: view.api_key,
        search_rank: view.search_rank,
        fetch_rank: view.fetch_rank,
        ..Default::default()
    }
}

fn web_function_from_proto(
    function: Option<v1::set_web_provider_order_request::Function>,
) -> Result<WebFunction, ConnectError> {
    match function {
        Some(v1::set_web_provider_order_request::Function::Search) => Ok(WebFunction::Search),
        Some(v1::set_web_provider_order_request::Function::Fetch) => Ok(WebFunction::Fetch),
        None | Some(v1::set_web_provider_order_request::Function::Unspecified) => {
            Err(connect_error::internal("unknown web function".to_owned()))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::error::Error;
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::{env, fs, io};

    use axum::http::HeaderMap;
    use buffa::Message;
    use buffa::bytes::Bytes;
    use buffa::view::HasMessageView;
    use connectrpc::{RequestContext, ServiceRequest};
    use lemma_core::{
        Adapter, ApiFormat, BoxEventStream, Connector, ContextWindowRegistry, Endpoint, Failure,
        FailureReason, ModelError, ModelRequest, RegistryProvider,
    };
    use lemma_proto::lemma::v1;
    use lemma_store::provider::{
        CreateProviderInput, ProviderError, ProviderModel, ProviderService,
    };
    use uuid::Uuid;

    use super::ProviderRpc;
    use crate::rpc::service_stub::ProviderService as _;

    #[derive(Debug)]
    struct StubAdapter;

    impl Adapter for StubAdapter {
        async fn stream(&self, _req: ModelRequest) -> Result<BoxEventStream, ModelError> {
            Err(ModelError::new(Failure::new(
                FailureReason::ProviderUnreachable,
                "no upstream".to_owned(),
            )))
        }
    }

    #[derive(Debug)]
    struct StubConnector;

    impl Connector for StubConnector {
        type Adapter = StubAdapter;

        fn connect(&self, _endpoint: Endpoint) -> StubAdapter {
            StubAdapter
        }

        async fn list_models(&self, _endpoint: Endpoint) -> Result<Vec<String>, ModelError> {
            Ok(vec!["stub-model".to_owned()])
        }

        async fn fetch_context_windows(&self) -> Result<ContextWindowRegistry, ModelError> {
            Ok(ContextWindowRegistry {
                providers: vec![RegistryProvider {
                    api_url: "https://api.anthropic.com".to_owned(),
                    context_windows: HashMap::from([("claude-a".to_owned(), 123_456)]),
                }],
            })
        }
    }

    fn data_dir() -> io::Result<PathBuf> {
        let dir = env::temp_dir().join(format!("lemma-provider-rpc-{}", Uuid::new_v4()));
        fs::create_dir_all(&dir)?;
        Ok(dir)
    }

    fn service(data_dir: &Path) -> Result<Arc<ProviderService<StubConnector>>, ProviderError> {
        ProviderService::open(data_dir, "test-secret-key", StubConnector).map(Arc::new)
    }

    #[tokio::test]
    async fn new_models_carries_the_looked_up_window_and_the_format_defaults()
    -> Result<(), Box<dyn Error>> {
        let dir = data_dir()?;
        let rpc = ProviderRpc::new(service(&dir)?);
        let body = Bytes::from(
            v1::NewModelsRequest {
                api_format: v1::ApiFormat::Anthropic.into(),
                base_url: "https://api.anthropic.com".to_owned(),
                ids: vec!["claude-a".to_owned(), "claude-b".to_owned()],
                ..Default::default()
            }
            .encode_to_vec(),
        );
        let view = v1::NewModelsRequest::decode_view(&body)?;
        let request = ServiceRequest::<v1::NewModelsRequest>::from_parts(&view, &body);

        let models = rpc
            .new_models(RequestContext::new(HeaderMap::new()), request)
            .await?
            .body
            .models;

        assert_eq!(
            models
                .iter()
                .map(|model| model.id.as_str())
                .collect::<Vec<_>>(),
            ["claude-a", "claude-b"],
            "one model per requested id, in request order"
        );
        assert_eq!(models[0].name, "claude-a");
        assert!(models[0].enabled);
        assert_eq!(models[0].context_window, 123_456, "models.dev window");
        assert_eq!(models[1].context_window, 1_000_000, "default window");
        assert!(
            models[0]
                .capabilities
                .as_option()
                .is_some_and(|capabilities| capabilities.tools),
            "the defaults of the API format"
        );
        assert!(
            models[0]
                .params
                .iter()
                .any(|param| param.key == "max_tokens"),
            "the Anthropic defaults mount max_tokens: {:?}",
            models[0].params
        );
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }

    #[tokio::test]
    async fn the_stub_connector_lists_one_model_and_refuses_to_stream() -> Result<(), Box<dyn Error>>
    {
        let dir = data_dir()?;
        let domain = service(&dir)?;
        let created = domain
            .create(CreateProviderInput {
                api_format: ApiFormat::Anthropic,
                identifier: "stub".to_owned(),
                name: "Stub".to_owned(),
                base_url: "https://api.anthropic.com".to_owned(),
                api_key: String::new(),
                api_path: String::new(),
                models_path: String::new(),
                models: vec![ProviderModel::new(
                    "stub-model",
                    ApiFormat::Anthropic,
                    1_000,
                )],
            })
            .await?;

        assert_eq!(domain.fetch_models(created.id).await?, ["stub-model"]);
        assert!(domain.check(created.id, "stub-model").await.is_err());
        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
