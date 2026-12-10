use connectrpc::ConnectError;
use lemma_model::ApiFormat;
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::model::{Features, FeaturesView};
use lemma_proto::lemma::v1::{ErrorReason, Provider};
use lemma_provider::{
    ModelFeatures, ProviderError, ProviderModel, ProviderSource, ProviderView, WebFunction,
    WebProviderKind, WebProviderView,
};

use crate::anthropic_mapping::{anthropic_features_from_proto, anthropic_features_to_proto};
use crate::gemini_mapping::{gemini_features_from_proto, gemini_features_to_proto};
use crate::openai_chat_mapping::{features_from_proto, features_to_proto};
use crate::openai_responses_mapping::{responses_features_from_proto, responses_features_to_proto};

pub(crate) fn format_from_proto(format: v1::ApiFormat) -> Option<ApiFormat> {
    match format {
        v1::ApiFormat::Openai => Some(ApiFormat::OpenAiCompatible),
        v1::ApiFormat::OpenaiResponses => Some(ApiFormat::OpenAiResponses),
        v1::ApiFormat::Anthropic => Some(ApiFormat::Anthropic),
        v1::ApiFormat::Gemini => Some(ApiFormat::Gemini),
        _ => None,
    }
}

pub(crate) fn format_to_proto(format: ApiFormat) -> v1::ApiFormat {
    match format {
        ApiFormat::OpenAiCompatible => v1::ApiFormat::Openai,
        ApiFormat::OpenAiResponses => v1::ApiFormat::OpenaiResponses,
        ApiFormat::Anthropic => v1::ApiFormat::Anthropic,
        ApiFormat::Gemini => v1::ApiFormat::Gemini,
    }
}

pub(crate) fn models_from_proto<'model: 'request, 'request>(
    models: impl IntoIterator<Item = &'request v1::ModelView<'model>>,
    fallback_format: ApiFormat,
) -> Vec<ProviderModel> {
    models
        .into_iter()
        .map(|model| {
            let features = match &model.features {
                Some(FeaturesView::OpenaiChat(chat)) => {
                    ModelFeatures::OpenaiChat(Box::new(features_from_proto(chat)))
                }
                Some(FeaturesView::OpenaiResponses(r)) => {
                    ModelFeatures::OpenaiResponses(Box::new(responses_features_from_proto(r)))
                }
                Some(FeaturesView::Anthropic(a)) => {
                    ModelFeatures::Anthropic(Box::new(anthropic_features_from_proto(a)))
                }
                Some(FeaturesView::Gemini(g)) => {
                    ModelFeatures::Gemini(Box::new(gemini_features_from_proto(g)))
                }
                None => ModelFeatures::default_for(fallback_format),
            };
            ProviderModel {
                id: model.id.to_string(),
                name: model.name.to_string(),
                enabled: model.enabled,
                context_window: model.context_window,
                vendor: model.vendor.to_string(),
                release_date: model.release_date.to_string(),
                features,
            }
        })
        .collect()
}

fn models_to_proto(models: Vec<ProviderModel>) -> Vec<v1::Model> {
    models
        .into_iter()
        .map(|model| {
            let features = match model.features {
                ModelFeatures::OpenaiChat(chat) => {
                    Features::OpenaiChat(Box::new(features_to_proto(*chat)))
                }
                ModelFeatures::OpenaiResponses(resp) => {
                    Features::OpenaiResponses(Box::new(responses_features_to_proto(*resp)))
                }
                ModelFeatures::Anthropic(anth) => {
                    Features::Anthropic(Box::new(anthropic_features_to_proto(*anth)))
                }
                ModelFeatures::Gemini(gem) => {
                    Features::Gemini(Box::new(gemini_features_to_proto(*gem)))
                }
            };
            v1::Model {
                id: model.id,
                name: model.name,
                enabled: model.enabled,
                context_window: model.context_window,
                vendor: model.vendor,
                release_date: model.release_date,
                features: Some(features),
                ..Default::default()
            }
        })
        .collect()
}

pub(crate) fn to_proto(view: ProviderView) -> Provider {
    let source = match view.source {
        ProviderSource::Predefined => v1::ProviderSource::Predefined,
        ProviderSource::Custom => v1::ProviderSource::Custom,
    };
    Provider {
        id: view.id.to_string(),
        source: source.into(),
        vendor: view.vendor,
        identifier: view.identifier,
        name: view.name,
        enabled: view.enabled,
        api_format: format_to_proto(view.api_format).into(),
        base_url: view.base_url,
        api_path: view.api_path,
        models_path: view.models_path,
        api_key: view.api_key,
        models: models_to_proto(view.models),
        preset_modified: view.preset_modified,
        ..Default::default()
    }
}

pub(crate) fn web_to_proto(view: WebProviderView) -> v1::WebProvider {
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

pub(crate) fn web_function_from_proto(
    function: Option<v1::set_web_provider_order_request::Function>,
) -> Result<WebFunction, ConnectError> {
    match function {
        Some(v1::set_web_provider_order_request::Function::Search) => Ok(WebFunction::Search),
        Some(v1::set_web_provider_order_request::Function::Fetch) => Ok(WebFunction::Fetch),
        _ => Err(lemma_proto::app_error(ErrorReason::ProviderFieldsRequired)),
    }
}

pub(crate) fn map_domain(e: ProviderError) -> ConnectError {
    match e {
        ProviderError::FieldsRequired => {
            lemma_proto::app_error(ErrorReason::ProviderFieldsRequired)
        }
        ProviderError::ApiFormatInvalid => lemma_proto::app_error(ErrorReason::ApiFormatInvalid),
        ProviderError::KeyRequired => lemma_proto::app_error(ErrorReason::ProviderKeyRequired),
        ProviderError::ModelRequired => lemma_proto::app_error(ErrorReason::ModelRequired),
        ProviderError::IdentifierInvalid => {
            lemma_proto::app_error(ErrorReason::ProviderIdentifierInvalid)
        }
        ProviderError::IdentifierTaken => {
            lemma_proto::app_error(ErrorReason::ProviderIdentifierTaken)
        }
        ProviderError::BaseUrlInvalid => {
            lemma_proto::app_error(ErrorReason::ProviderBaseUrlInvalid)
        }
        ProviderError::NotFound => lemma_proto::app_error(ErrorReason::ProviderNotFound),
        ProviderError::Store(m) => ConnectError::internal(format!("db: {m}")),
        e @ (ProviderError::Crypto(_) | ProviderError::Fetch(_) | ProviderError::Check(_)) => {
            ConnectError::internal(e.to_string())
        }
    }
}

pub(crate) fn require_format(format: Option<v1::ApiFormat>) -> Result<ApiFormat, ConnectError> {
    format
        .and_then(format_from_proto)
        .ok_or_else(|| lemma_proto::app_error(ErrorReason::ApiFormatInvalid))
}
