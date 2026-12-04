use std::fmt::Debug;

use crate::adapter::{DeepSeekWebBackend, ExaWebBackend, HttpTransport, NativeWebBackend};
use crate::model::Connector;
use crate::provider::{ProviderError, ProviderService, WebFunction, WebProviderKind};
use crate::tool::{LocalExecEnv, ToolRegistry, WebFetchBackend, WebFetchTool, WebSearchBackend, WebSearchTool};

pub(crate) async fn register_web_tools<C: Connector, T: HttpTransport + Debug>(
    registry: &mut ToolRegistry<LocalExecEnv>,
    providers: &ProviderService<C>,
    transport: &T,
) -> Result<(), ProviderError> {
    let mut search: Vec<Box<dyn WebSearchBackend>> = Vec::new();
    for backend in providers.web_backends(WebFunction::Search).await? {
        let (base_url, api_key, transport) = (backend.base_url, backend.api_key, transport.clone());
        // Native cannot search, so a search backend is Exa or DeepSeek.
        if backend.kind == WebProviderKind::Exa {
            search.push(Box::new(ExaWebBackend::new(base_url, api_key, transport)));
        } else {
            search.push(Box::new(DeepSeekWebBackend::new(base_url, api_key, transport)));
        }
    }
    let mut fetch: Vec<Box<dyn WebFetchBackend>> = Vec::new();
    for backend in providers.web_backends(WebFunction::Fetch).await? {
        let (base_url, api_key, transport) = (backend.base_url, backend.api_key, transport.clone());
        fetch.push(match backend.kind {
            WebProviderKind::Native => Box::new(NativeWebBackend::new(transport)),
            WebProviderKind::Exa => Box::new(ExaWebBackend::new(base_url, api_key, transport)),
            WebProviderKind::DeepSeek => Box::new(DeepSeekWebBackend::new(base_url, api_key, transport)),
        });
    }
    if !search.is_empty() {
        registry.register(WebSearchTool::new(search));
    }
    if !fetch.is_empty() {
        registry.register(WebFetchTool::new(fetch));
    }
    Ok(())
}
