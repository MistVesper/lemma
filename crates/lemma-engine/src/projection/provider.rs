use lemma_core::wire;
use lemma_store::provider::{
    ProviderModel, ProviderSource, ProviderView, WebProviderKind, WebProviderView,
};

pub(crate) fn provider(view: ProviderView) -> wire::Provider {
    let source = match view.source {
        ProviderSource::Predefined => wire::ProviderSource::Predefined,
        ProviderSource::Custom => wire::ProviderSource::Custom,
    };
    wire::Provider {
        id: view.id.to_string(),
        source,
        formats: view.formats,
        identifier: view.identifier,
        name: view.name,
        enabled: view.enabled,
        api_format: view.api_format,
        base_url: view.base_url,
        api_path: view.api_path,
        models_path: view.models_path,
        api_key: view.api_key,
        models: view.models.into_iter().map(model).collect(),
        preset_modified: view.preset_modified,
    }
}

pub(crate) fn model(model: ProviderModel) -> wire::Model {
    wire::Model {
        id: model.id,
        name: model.name,
        enabled: model.enabled,
        context_window: model.context_window.map(i64::from),
        vendor: model.vendor,
        release_date: model.release_date,
        capabilities: model.capabilities,
        params: model.params,
    }
}

pub(crate) fn web_provider(view: WebProviderView) -> wire::WebProvider {
    let kind = match view.kind {
        WebProviderKind::Native => wire::WebProviderKind::Native,
        WebProviderKind::Exa => wire::WebProviderKind::Exa,
        WebProviderKind::DeepSeek => wire::WebProviderKind::DeepSeek,
    };
    wire::WebProvider {
        id: view.id.to_string(),
        kind,
        name: view.name,
        enabled: view.enabled,
        api_key: view.api_key,
        search_rank: view.search_rank,
        fetch_rank: view.fetch_rank,
    }
}
