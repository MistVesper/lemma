use buffa::MessageField;
use connectrpc::ConnectError;
use lemma_core::{
    ApiFormat, CAPABILITY_CATALOG, CapabilityCatalogEntry, ModelCapabilities, PARAM_CATALOG,
    ParamCatalogEntry, ParamDomain, ParamSpec, ParamSurface, unlisted_model_defaults,
};
use lemma_proto::lemma::v1;
use lemma_proto::lemma::v1::param_spec::{Domain, DomainView};
use lemma_proto::lemma::v1::{ErrorReason, Provider};
use lemma_store::provider::{ProviderError, ProviderModel, ProviderSource, ProviderView};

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

fn surface_to_proto(surface: ParamSurface) -> v1::ParamSurface {
    match surface {
        ParamSurface::Capability => v1::ParamSurface::Capability,
        ParamSurface::Pill => v1::ParamSurface::Pill,
        ParamSurface::Params => v1::ParamSurface::Params,
        ParamSurface::Web => v1::ParamSurface::Web,
    }
}

fn capabilities_from_proto(cap: Option<&v1::ModelCapabilitiesView<'_>>) -> ModelCapabilities {
    let Some(c) = cap else {
        return ModelCapabilities::default();
    };
    ModelCapabilities {
        tools: c.tools,
        image_input: c.image_input,
        audio_input: c.audio_input,
        video_input: c.video_input,
        file_input: c.file_input,
        developer_role: c.developer_role,
        stream_include_usage: c.stream_include_usage,
        prompt_cache_key: c.prompt_cache_key,
        encrypted_reasoning: c.encrypted_reasoning,
        deepseek_web_search: c.deepseek_web_search,
        glm_web_search: c.glm_web_search,
        google_search: c.google_search,
        url_context: c.url_context,
    }
}

fn capabilities_to_proto(c: ModelCapabilities) -> v1::ModelCapabilities {
    v1::ModelCapabilities {
        tools: c.tools,
        image_input: c.image_input,
        audio_input: c.audio_input,
        video_input: c.video_input,
        file_input: c.file_input,
        developer_role: c.developer_role,
        stream_include_usage: c.stream_include_usage,
        prompt_cache_key: c.prompt_cache_key,
        encrypted_reasoning: c.encrypted_reasoning,
        deepseek_web_search: c.deepseek_web_search,
        glm_web_search: c.glm_web_search,
        google_search: c.google_search,
        url_context: c.url_context,
        ..Default::default()
    }
}

fn param_spec_from_proto(spec: &v1::ParamSpecView<'_>) -> Option<ParamSpec> {
    let domain = match &spec.domain {
        Some(DomainView::Flag(b)) => ParamDomain::Bool {
            default_value: b.default_value,
        },
        Some(DomainView::IntRange(r)) => ParamDomain::IntRange {
            min: r.min,
            max: r.max,
            default_value: r.default_value,
        },
        Some(DomainView::FloatRange(r)) => ParamDomain::FloatRange {
            min: r.min,
            max: r.max,
            default_value: r.default_value,
        },
        Some(DomainView::Choice(e)) => ParamDomain::Enum {
            values: e.values.iter().map(ToString::to_string).collect(),
            default_value: e.default_value.map(ToString::to_string),
        },
        Some(DomainView::StringList(s)) => ParamDomain::StringList {
            max_items: s.max_items,
        },
        None => return None,
    };
    Some(ParamSpec {
        key: spec.key.to_string(),
        domain,
    })
}

pub(crate) fn param_spec_to_proto(spec: ParamSpec) -> v1::ParamSpec {
    let domain = match spec.domain {
        ParamDomain::Bool { default_value } => Domain::Flag(Box::new(v1::BoolDomain {
            default_value,
            ..Default::default()
        })),
        ParamDomain::IntRange {
            min,
            max,
            default_value,
        } => Domain::IntRange(Box::new(v1::IntRangeDomain {
            min,
            max,
            default_value,
            ..Default::default()
        })),
        ParamDomain::FloatRange {
            min,
            max,
            default_value,
        } => Domain::FloatRange(Box::new(v1::FloatRangeDomain {
            min,
            max,
            default_value,
            ..Default::default()
        })),
        ParamDomain::Enum {
            values,
            default_value,
        } => Domain::Choice(Box::new(v1::EnumDomain {
            values,
            default_value,
            ..Default::default()
        })),
        ParamDomain::StringList { max_items } => {
            Domain::StringList(Box::new(v1::StringListDomain {
                max_items,
                ..Default::default()
            }))
        }
    };
    v1::ParamSpec {
        key: spec.key,
        domain: Some(domain),
        ..Default::default()
    }
}

pub(crate) fn models_from_proto<'model: 'request, 'request>(
    models: impl IntoIterator<Item = &'request v1::ModelView<'model>>,
) -> Result<Vec<ProviderModel>, ConnectError> {
    models
        .into_iter()
        .map(|model| {
            let mut params = Vec::with_capacity(model.params.len());
            for raw in &model.params {
                let Some(spec) = param_spec_from_proto(raw) else {
                    return Err(lemma_proto::app_error(ErrorReason::ModelParamsInvalid));
                };
                params.push(spec);
            }
            Ok(ProviderModel {
                id: model.id.to_string(),
                name: model.name.to_string(),
                enabled: model.enabled,
                context_window: model.context_window,
                vendor: model.vendor.to_string(),
                release_date: model.release_date.to_string(),
                capabilities: capabilities_from_proto(model.capabilities.as_option()),
                params,
            })
        })
        .collect()
}

fn models_to_proto(models: Vec<ProviderModel>) -> Vec<v1::Model> {
    models
        .into_iter()
        .map(|model| v1::Model {
            id: model.id,
            name: model.name,
            enabled: model.enabled,
            context_window: model.context_window,
            vendor: model.vendor,
            release_date: model.release_date,
            capabilities: MessageField::some(capabilities_to_proto(model.capabilities)),
            params: model.params.into_iter().map(param_spec_to_proto).collect(),
            ..Default::default()
        })
        .collect()
}

pub(crate) fn capability_catalog_to_proto() -> Vec<v1::CapabilityCatalogItem> {
    CAPABILITY_CATALOG
        .iter()
        .map(|entry: &CapabilityCatalogEntry| v1::CapabilityCatalogItem {
            api_format: format_to_proto(entry.api_format).into(),
            key: entry.key.to_owned(),
            surface: surface_to_proto(entry.surface).into(),
            wire: entry.wire.to_owned(),
            vendors: entry.vendors.iter().map(|s| (*s).to_owned()).collect(),
            ..Default::default()
        })
        .collect()
}

pub(crate) fn param_catalog_to_proto() -> Vec<v1::ParamCatalogItem> {
    PARAM_CATALOG
        .iter()
        .map(|entry: &ParamCatalogEntry| v1::ParamCatalogItem {
            api_format: format_to_proto(entry.api_format).into(),
            template: MessageField::some(param_spec_to_proto(
                entry.template.to_param_spec(entry.key),
            )),
            surface: surface_to_proto(entry.surface).into(),
            wire: entry.wire.to_owned(),
            group: entry.group.to_owned(),
            step: entry.step,
            vendors: entry.vendors.iter().map(|s| (*s).to_owned()).collect(),
            reasoning: entry.key.is_reasoning(),
            ..Default::default()
        })
        .collect()
}

pub(crate) fn model_templates_to_proto() -> Vec<v1::ModelTemplate> {
    ApiFormat::ALL
        .into_iter()
        .map(|api_format| {
            let (capabilities, params) = unlisted_model_defaults(api_format, true);
            v1::ModelTemplate {
                api_format: format_to_proto(api_format).into(),
                capabilities: MessageField::some(capabilities_to_proto(capabilities)),
                params: params.into_iter().map(param_spec_to_proto).collect(),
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

pub(crate) fn map_domain(e: ProviderError) -> ConnectError {
    use ErrorReason as R;
    match e {
        ProviderError::FieldsRequired => lemma_proto::app_error(R::ProviderFieldsRequired),
        ProviderError::KeyRequired => lemma_proto::app_error(R::ProviderKeyRequired),
        ProviderError::ModelRequired => lemma_proto::app_error(R::ModelRequired),
        ProviderError::IdentifierInvalid => lemma_proto::app_error(R::ProviderIdentifierInvalid),
        ProviderError::IdentifierTaken => lemma_proto::app_error(R::ProviderIdentifierTaken),
        ProviderError::BaseUrlInvalid => lemma_proto::app_error(R::ProviderBaseUrlInvalid),
        ProviderError::ModelParamsInvalid(_) => lemma_proto::app_error(R::ModelParamsInvalid),
        ProviderError::NotFound => lemma_proto::app_error(R::ProviderNotFound),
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
