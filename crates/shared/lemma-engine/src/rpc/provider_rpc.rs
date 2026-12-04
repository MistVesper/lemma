use std::sync::Arc;

use connectrpc::{ConnectError, RequestContext, Response, ServiceRequest, ServiceResult};
use lemma_proto::app_error;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::{
    CheckProviderRequest, CheckProviderResponse, CreateCustomProviderRequest, CreateCustomProviderResponse,
    DeleteCustomProviderRequest, DeleteCustomProviderResponse, ErrorReason, FetchModelsRequest, FetchModelsResponse,
    ListProvidersRequest, ListProvidersResponse, ListWebProvidersRequest, ListWebProvidersResponse, Provider,
    SetWebProviderOrderRequest, SetWebProviderOrderResponse, UpdateCustomProviderRequest, UpdateCustomProviderResponse,
    UpdatePredefinedProviderRequest, UpdatePredefinedProviderResponse, UpdateWebProviderRequest,
    UpdateWebProviderResponse,
};

use crate::model::{ApiFormat, Connector};
use crate::provider::{
    CreateCustomInput, ProviderError, ProviderModel, ProviderService, ProviderSource, ProviderView, UpdateCustomInput,
    UpdatePredefinedInput, UpdateWebInput, WebFunction, WebProviderKind, WebProviderView,
};
use crate::rpc::parse_id::parse_id;

#[derive(Debug)]
pub(crate) struct ProviderRpc<C> {
    pub(crate) domain: Arc<ProviderService<C>>,
}

impl From<ProviderError> for ConnectError {
    fn from(e: ProviderError) -> Self {
        let reason = match e {
            ProviderError::FieldsRequired => ErrorReason::ProviderFieldsRequired,
            ProviderError::IdentifierInvalid => ErrorReason::ProviderIdentifierInvalid,
            ProviderError::IdentifierTaken => ErrorReason::ProviderIdentifierTaken,
            ProviderError::BaseUrlInvalid => ErrorReason::ProviderBaseUrlInvalid,
            ProviderError::ApiFormatInvalid => ErrorReason::ApiFormatInvalid,
            ProviderError::KeyRequired => ErrorReason::ProviderKeyRequired,
            ProviderError::ModelRequired => ErrorReason::ModelRequired,
            ProviderError::NotFound => ErrorReason::ProviderNotFound,
            ProviderError::Store(message) => return Self::internal(format!("db: {message}")),
            ProviderError::Crypto(_) | ProviderError::Fetch(_) | ProviderError::Check(_) => {
                return Self::internal(e.to_string());
            }
        };
        app_error(reason)
    }
}

#[allow(refining_impl_trait)]
impl<C: Connector> v1::ProviderService for ProviderRpc<C> {
    async fn list_providers(
        &self,
        _ctx: RequestContext,
        _request: ServiceRequest<'_, ListProvidersRequest>,
    ) -> ServiceResult<ListProvidersResponse> {
        let providers = self.domain.list().await?.into_iter().map(provider_to_proto).collect();
        Response::ok(ListProvidersResponse { providers, ..Default::default() })
    }

    async fn create_custom_provider(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, CreateCustomProviderRequest>,
    ) -> ServiceResult<CreateCustomProviderResponse> {
        let input = CreateCustomInput {
            api_format: require_format(request.api_format.as_known())?,
            identifier: request.identifier.to_owned(),
            name: request.name.to_owned(),
            base_url: request.base_url.to_owned(),
            api_key: request.api_key.to_owned(),
            api_path: request.api_path.to_owned(),
            models_path: request.models_path.to_owned(),
            models: models_from_proto(request.models.iter()),
        };
        let provider = provider_to_proto(self.domain.create_custom(input).await?).into();
        Response::ok(CreateCustomProviderResponse { provider, ..Default::default() })
    }

    async fn update_custom_provider(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, UpdateCustomProviderRequest>,
    ) -> ServiceResult<UpdateCustomProviderResponse> {
        let input = UpdateCustomInput {
            name: request.name.map(str::to_owned),
            base_url: request.base_url.map(str::to_owned),
            api_key: request.api_key.map(str::to_owned),
            api_path: request.api_path.map(str::to_owned),
            models_path: request.models_path.map(str::to_owned),
            enabled: request.enabled,
            models: request.models.as_option().map(|patch| models_from_proto(patch.models.iter())),
        };
        let provider = provider_to_proto(self.domain.update_custom(parse_id(request.id)?, input).await?).into();
        Response::ok(UpdateCustomProviderResponse { provider, ..Default::default() })
    }

    async fn update_predefined_provider(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, UpdatePredefinedProviderRequest>,
    ) -> ServiceResult<UpdatePredefinedProviderResponse> {
        let default_api_format = request.default_api_format.map(|format| require_format(format.as_known()));
        let input = UpdatePredefinedInput {
            api_key: request.api_key.map(str::to_owned),
            enabled: request.enabled,
            default_api_format: default_api_format.transpose()?,
        };
        let provider = provider_to_proto(self.domain.update_predefined(parse_id(request.id)?, input).await?).into();
        Response::ok(UpdatePredefinedProviderResponse { provider, ..Default::default() })
    }

    async fn delete_custom_provider(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, DeleteCustomProviderRequest>,
    ) -> ServiceResult<DeleteCustomProviderResponse> {
        self.domain.delete_custom(parse_id(request.id)?).await?;
        Response::ok(DeleteCustomProviderResponse::default())
    }

    async fn fetch_models(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, FetchModelsRequest>,
    ) -> ServiceResult<FetchModelsResponse> {
        let models = self.domain.fetch_models(parse_id(request.id)?).await?;
        Response::ok(FetchModelsResponse { models, ..Default::default() })
    }

    /// A failed check is a successful response carrying the failure.
    async fn check_provider(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, CheckProviderRequest>,
    ) -> ServiceResult<CheckProviderResponse> {
        let error = match self.domain.check(parse_id(request.id)?, request.model).await {
            Ok(()) => String::new(),
            Err(ProviderError::Check(message)) => message,
            Err(e) => return Err(e.into()),
        };
        Response::ok(CheckProviderResponse { error, ..Default::default() })
    }

    async fn list_web_providers(
        &self,
        _ctx: RequestContext,
        _request: ServiceRequest<'_, ListWebProvidersRequest>,
    ) -> ServiceResult<ListWebProvidersResponse> {
        let providers = self.domain.list_web().await?.into_iter().map(web_provider_to_proto).collect();
        Response::ok(ListWebProvidersResponse { providers, ..Default::default() })
    }

    async fn update_web_provider(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, UpdateWebProviderRequest>,
    ) -> ServiceResult<UpdateWebProviderResponse> {
        let input = UpdateWebInput { api_key: request.api_key.map(str::to_owned), enabled: request.enabled };
        let provider = web_provider_to_proto(self.domain.update_web(parse_id(request.id)?, input).await?).into();
        Response::ok(UpdateWebProviderResponse { provider, ..Default::default() })
    }

    async fn set_web_provider_order(
        &self,
        _ctx: RequestContext,
        request: ServiceRequest<'_, SetWebProviderOrderRequest>,
    ) -> ServiceResult<SetWebProviderOrderResponse> {
        let function = match request.function.as_known() {
            Some(v1::set_web_provider_order_request::Function::Search) => WebFunction::Search,
            Some(v1::set_web_provider_order_request::Function::Fetch) => WebFunction::Fetch,
            _ => return Err(app_error(ErrorReason::ProviderFieldsRequired)),
        };
        let ids = request.ids.iter().map(|id| parse_id(id)).collect::<Result<Vec<_>, _>>()?;
        let providers = self.domain.set_web_order(function, &ids).await?;
        let providers = providers.into_iter().map(web_provider_to_proto).collect();
        Response::ok(SetWebProviderOrderResponse { providers, ..Default::default() })
    }
}

fn require_format(format: Option<v1::ApiFormat>) -> Result<ApiFormat, ConnectError> {
    match format {
        Some(v1::ApiFormat::Openai) => Ok(ApiFormat::OpenAiCompatible),
        Some(v1::ApiFormat::Anthropic) => Ok(ApiFormat::Anthropic),
        Some(v1::ApiFormat::Gemini) => Ok(ApiFormat::Gemini),
        _ => Err(app_error(ErrorReason::ApiFormatInvalid)),
    }
}

fn format_to_proto(format: ApiFormat) -> v1::ApiFormat {
    match format {
        ApiFormat::OpenAiCompatible => v1::ApiFormat::Openai,
        ApiFormat::Anthropic => v1::ApiFormat::Anthropic,
        ApiFormat::Gemini => v1::ApiFormat::Gemini,
    }
}

fn models_from_proto<'model: 'request, 'request>(
    models: impl IntoIterator<Item = &'request v1::ModelView<'model>>,
) -> Vec<ProviderModel> {
    models
        .into_iter()
        .map(|model| ProviderModel { id: model.id.to_owned(), tool_calling: model.tool_calling })
        .collect()
}

fn provider_to_proto(view: ProviderView) -> Provider {
    let models =
        view.models.into_iter().map(|m| v1::Model { id: m.id, tool_calling: m.tool_calling, ..Default::default() });
    let source = match view.source {
        ProviderSource::Custom => v1::provider::Source::Custom(Box::new(v1::CustomProvider {
            identifier: view.identifier,
            name: view.name,
            api_format: format_to_proto(view.api_format).into(),
            base_url: view.base_url,
            api_path: view.api_path,
            models_path: view.models_path,
            models: models.collect(),
            ..Default::default()
        })),
        ProviderSource::Predefined => v1::provider::Source::Predefined(Box::new(v1::PredefinedProvider {
            identifier: view.identifier,
            name: view.name,
            api_formats: view.api_formats.into_iter().map(|format| format_to_proto(format).into()).collect(),
            default_api_format: format_to_proto(view.api_format).into(),
            models: models.collect(),
            ..Default::default()
        })),
    };
    Provider {
        id: view.id.to_string(),
        enabled: view.enabled,
        api_key: view.api_key,
        source: Some(source),
        ..Default::default()
    }
}

fn web_provider_to_proto(view: WebProviderView) -> v1::WebProvider {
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
