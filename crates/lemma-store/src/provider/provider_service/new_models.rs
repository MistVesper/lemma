use std::sync::Arc;
use std::time::{Duration, Instant};

use lemma_core::{ApiFormat, Connector, ModelRegistry};

use crate::provider::preset;
use crate::provider::provider_model::{DEFAULT_CONTEXT_WINDOW, ProviderModel};
use crate::provider::published_model;

use super::providers::ProviderService;

const REGISTRY_TTL: Duration = Duration::from_secs(24 * 60 * 60);

impl<C: Connector> ProviderService<C> {
    /// Builds one enabled model per id in `ids`, in request order.
    ///
    /// An id a vendor preset lists for `api_format` on the host of `base_url` is a copy of
    /// the preset model. Any other id gets the metadata models.dev publishes for it, and one
    /// models.dev does not list, or every one while the registry is unavailable, gets the
    /// defaults of `api_format` and a window of 1,000,000 tokens.
    #[must_use]
    pub async fn new_models(
        &self,
        api_format: ApiFormat,
        base_url: &str,
        ids: &[String],
    ) -> Vec<ProviderModel> {
        let vendor_models =
            preset::find_format(api_format, base_url).map_or_else(Vec::new, |f| (f.models)());
        let preset_model = |id: &String| vendor_models.iter().find(|model| model.id == *id);
        let registry = if ids.iter().all(|id| preset_model(id).is_some()) {
            None
        } else {
            self.model_registry().await
        };
        ids.iter()
            .map(|id| {
                if let Some(model) = preset_model(id) {
                    return model.clone();
                }
                let published = registry
                    .as_deref()
                    .and_then(|registry| registry.find(base_url, id));
                match published {
                    Some(published) => {
                        published_model::build(id, api_format, published, &vendor_models)
                    }
                    None => ProviderModel::new(id, api_format, DEFAULT_CONTEXT_WINDOW),
                }
            })
            .collect()
    }

    async fn model_registry(&self) -> Option<Arc<ModelRegistry>> {
        let mut cached = self.model_registry.lock().await;
        if let Some((fetched_at, registry)) = cached.as_ref()
            && fetched_at.elapsed() < REGISTRY_TTL
        {
            return Some(Arc::clone(registry));
        }
        match self.connector.fetch_model_registry().await {
            Ok(registry) => {
                let registry = Arc::new(registry);
                *cached = Some((Instant::now(), Arc::clone(&registry)));
                Some(registry)
            }
            Err(error) => {
                tracing::warn!(%error, "models.dev registry unavailable");
                None
            }
        }
    }
}
