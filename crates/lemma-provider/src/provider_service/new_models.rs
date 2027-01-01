use lemma_core::ApiFormat;

use crate::provider_model::ProviderModel;
use crate::{preset, published_model};

use super::providers::ProviderService;

impl ProviderService {
    /// Builds one enabled model per id in `ids`, in request order.
    ///
    /// An id a vendor preset lists for `api_format` on the host of `base_url` is a copy of
    /// the preset model. Any other id gets the metadata of the local model catalog, and one the
    /// catalog does not list gets the defaults of `api_format` and no context window. Never
    /// waits for the network.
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
            self.model_catalog.registry().await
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
                    None => ProviderModel::new(id, api_format, None),
                }
            })
            .collect()
    }
}
