use lemma_core::wire;
use lemma_provider::{
    ProviderEndpointView, ProviderModel, ProviderView, WebProviderKind, WebProviderView,
};

pub(crate) fn provider(view: ProviderView) -> wire::Provider {
    wire::Provider {
        id: view.id,
        name: view.name,
        builtin: view.builtin,
        resettable: view.resettable,
        endpoints: view.endpoints.into_iter().map(endpoint).collect(),
    }
}

fn endpoint(view: ProviderEndpointView) -> wire::ProviderEndpoint {
    wire::ProviderEndpoint {
        id: view.id,
        api_format: view.api_format,
        enabled: view.enabled,
        base_url: view.base_url,
        api_path: view.api_path,
        api_key: view.api_key,
        models: view.models.into_iter().map(model).collect(),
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
        id: view.id,
        kind,
        name: view.name,
        enabled: view.enabled,
        api_key: view.api_key,
        search_rank: view.search_rank,
        fetch_rank: view.fetch_rank,
    }
}
