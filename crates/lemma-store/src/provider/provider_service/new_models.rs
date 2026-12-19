use std::sync::Arc;
use std::time::{Duration, Instant};

use lemma_core::{ApiFormat, Connector, ContextWindowRegistry};

use crate::provider::provider_model::ProviderModel;

use super::providers::ProviderService;

/// Context window of a model models.dev does not list, or of every model while
/// the registry is unavailable.
const DEFAULT_CONTEXT_WINDOW: u32 = 1_000_000;
const CONTEXT_WINDOW_TTL: Duration = Duration::from_secs(24 * 60 * 60);

impl<C: Connector> ProviderService<C> {
    /// Builds one enabled model per id in `ids`, in request order, carrying the
    /// default capabilities and parameter specs of `api_format` and the context
    /// window models.dev publishes for `base_url`.
    ///
    /// An id models.dev does not list, and every id while the registry is
    /// unavailable, gets the default window of 1,000,000 tokens.
    #[must_use]
    pub async fn new_models(
        &self,
        api_format: ApiFormat,
        base_url: &str,
        ids: &[String],
    ) -> Vec<ProviderModel> {
        let registry = self.context_windows().await;
        ids.iter()
            .map(|id| {
                let context_window = registry
                    .as_deref()
                    .and_then(|registry| registry.context_window(base_url, id))
                    .unwrap_or(DEFAULT_CONTEXT_WINDOW);
                ProviderModel::new(id, api_format, context_window)
            })
            .collect()
    }

    async fn context_windows(&self) -> Option<Arc<ContextWindowRegistry>> {
        let mut cached = self.context_windows.lock().await;
        if let Some((fetched_at, registry)) = cached.as_ref()
            && fetched_at.elapsed() < CONTEXT_WINDOW_TTL
        {
            return Some(Arc::clone(registry));
        }
        match self.connector.fetch_context_windows().await {
            Ok(registry) => {
                let registry = Arc::new(registry);
                *cached = Some((Instant::now(), Arc::clone(&registry)));
                Some(registry)
            }
            Err(error) => {
                tracing::warn!(%error, "models.dev context windows unavailable");
                None
            }
        }
    }
}
