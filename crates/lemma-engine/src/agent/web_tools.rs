use std::fmt::Debug;

use lemma_core::Connector;
use lemma_exec::adapter::{DeepSeekWebBackend, ExaWebBackend, HttpTransport, NativeWebBackend};
use lemma_exec::tool::{
    CancelToken, LocalExecEnv, ToolRegistry, WebFetchBackend, WebFetchTool, WebSearchBackend,
    WebSearchTool,
};
use lemma_store::provider::{
    ProviderError, ProviderService, WebBackend, WebProviderKind, WebSearchBackend as StoredSearch,
    WebSearchKind,
};

#[derive(Debug, Default)]
pub(crate) struct PreparedWebBackends {
    search: Vec<StoredSearch>,
    fetch: Vec<WebBackend>,
}

pub(crate) async fn load_web_backends<C: Connector>(
    providers: &ProviderService<C>,
    enabled: bool,
) -> Result<PreparedWebBackends, ProviderError> {
    if !enabled {
        return Ok(PreparedWebBackends::default());
    }
    Ok(PreparedWebBackends {
        search: providers.web_search_backends().await?,
        fetch: providers.web_fetch_backends().await?,
    })
}

pub(crate) fn mount_web_tools<T: HttpTransport + Debug>(
    registry: &mut ToolRegistry<LocalExecEnv>,
    prepared: PreparedWebBackends,
    transport: Option<&T>,
    cancel: &CancelToken,
) {
    let Some(transport) = transport else {
        return;
    };
    let search = prepared
        .search
        .into_iter()
        .map(|backend| -> Box<dyn WebSearchBackend> {
            match backend.kind {
                WebSearchKind::Exa => Box::new(ExaWebBackend::new(
                    backend.base_url,
                    backend.api_key,
                    transport.clone(),
                )),
                WebSearchKind::DeepSeek => Box::new(DeepSeekWebBackend::new(
                    backend.base_url,
                    backend.api_key,
                    transport.clone(),
                )),
            }
        })
        .collect::<Vec<_>>();
    let fetch = prepared
        .fetch
        .into_iter()
        .map(|backend| -> Box<dyn WebFetchBackend> {
            match backend.kind {
                WebProviderKind::Native => Box::new(NativeWebBackend::new(transport.clone())),
                WebProviderKind::Exa => Box::new(ExaWebBackend::new(
                    backend.base_url,
                    backend.api_key,
                    transport.clone(),
                )),
                WebProviderKind::DeepSeek => Box::new(DeepSeekWebBackend::new(
                    backend.base_url,
                    backend.api_key,
                    transport.clone(),
                )),
            }
        })
        .collect::<Vec<_>>();
    if !search.is_empty() {
        registry.register(WebSearchTool::with_cancel(search, cancel.clone()));
    }
    if !fetch.is_empty() {
        registry.register(WebFetchTool::with_cancel(fetch, cancel.clone()));
    }
}
